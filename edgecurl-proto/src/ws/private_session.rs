//! Transport-blind authenticated Private WebSocket (`/api/v1/private/ws`) session state machine
//! built on `tidecurl_utils`, enforcing monotonic `content.version` tracking and mitigating the
//! live `content.accountId == 0` wire quirk.

use std::{boxed::Box, collections::VecDeque, string::String};

use edgecurl_types::{
  AccountId, SessionId, Utf8Bytes,
  ws::{TradeEventContent, WsClientMessage, WsConnected, WsPing, WsPong, WsPrivateMessage},
};
use tidecurl_utils::{
  HeartbeatAction, HeartbeatTracker, JsonCodec, SequenceGap, http::trim_ascii_whitespace,
  utf8_from_string,
};
use vitrina::View;

use crate::{
  error::{DecodeError, EncodeError, WsProtocolError},
  ws::public_session::{WsOutbound, WsSessionConfig, format_client_ping_frame},
};

/// Out-of-order `content.version` regression observed on an incremental private `trade-event`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct VersionRegression {
  /// Previously highest observed `content.version`.
  previous: u64,
  /// Out-of-order lower `content.version` observed on the incoming frame.
  received: u64,
}

/// Inbound protocol event emitted by [`WsPrivateSession`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsPrivateEvent {
  /// Transport upgraded and ready to receive account snapshots and updates.
  TransportConnected,
  /// Transport disconnected; connection-local version baseline cleared.
  Disconnected,
  /// Server sent its initial authenticated `{"type":"connected","sid":"...","time":"..."}` frame.
  Connected(WsConnected),
  /// Server sent an application `ping` (a matching `pong` frame has already been enqueued).
  ServerPing(WsPing),
  /// Server replied to a client application `ping` with `pong`.
  Pong(WsPong),
  /// Incremental `trade-event` `content.version` jumped past `previous + 1` (snapshot resync
  /// recommended).
  VersionGap(SequenceGap),
  /// Incremental `trade-event` `content.version` moved backward relative to the highest observed
  /// version.
  VersionRegression(VersionRegression),
  /// Decoded private account `Snapshot` or incremental business `trade-event`.
  TradeEvent(Box<TradeEventContent>),
}

/// Deterministic, clock-free Sans-I/O session state machine for edgeX's authenticated Private
/// WebSocket (`/api/v1/private/ws`).
///
/// Private WebSocket streams authenticate on the HTTP Upgrade handshake
/// (`Endpoints::private_ws_connect_url` + `build_private_ws_sign_request`) and push events without
/// requiring any client `subscribe` frames. Because edgeX currently emits `content.accountId == 0`
/// on live sessions, [`Self::observed_account_id`] extracts the authoritative [`AccountId`] from
/// `content.data.account()[0].id()`.
#[derive(Debug, Clone)]
pub struct WsPrivateSession {
  config: WsSessionConfig,
  connected: bool,
  session_id: Option<SessionId>,
  observed_account_id: Option<AccountId>,
  last_version: Option<u64>,
  heartbeat: HeartbeatTracker,
  outbound: VecDeque<WsOutbound>,
  events: VecDeque<WsPrivateEvent>,
}

impl WsPrivateSession {
  /// Creates a new disconnected [`WsPrivateSession`] with `config`.
  #[inline]
  pub const fn new(config: WsSessionConfig) -> Self {
    Self {
      config,
      connected: false,
      session_id: None,
      observed_account_id: None,
      last_version: None,
      heartbeat: HeartbeatTracker::new(config.heartbeat(), 0),
      outbound: VecDeque::new(),
      events: VecDeque::new(),
    }
  }

  /// Returns the active [`WsSessionConfig`].
  #[inline]
  pub const fn config(&self) -> WsSessionConfig {
    self.config
  }

  /// Returns `true` when the transport is marked connected.
  #[inline]
  pub const fn is_connected(&self) -> bool {
    self.connected
  }

  /// Returns the server-assigned session UUID from the latest `connected` handshake, if received.
  #[inline]
  pub const fn session_id(&self) -> Option<&SessionId> {
    self.session_id.as_ref()
  }

  /// Returns the authoritative [`AccountId`] observed from `trade-event.content.data.account()[0]`,
  /// ignoring the broken `content.accountId == 0` wire field.
  #[inline]
  pub const fn observed_account_id(&self) -> Option<AccountId> {
    self.observed_account_id
  }

  /// Returns the highest observed `trade-event` `content.version` on this connection, if any.
  #[inline]
  pub const fn last_version(&self) -> Option<u64> {
    self.last_version
  }

  /// Pops the next outbound transport action, if any.
  #[inline]
  pub fn poll_outbound(&mut self) -> Option<WsOutbound> {
    self.outbound.pop_front()
  }

  /// Pops the next decoded inbound protocol event, if any.
  #[inline]
  pub fn poll_event(&mut self) -> Option<WsPrivateEvent> {
    self.events.pop_front()
  }

  fn enqueue_client_msg<C: JsonCodec>(
    &mut self,
    msg: &WsClientMessage,
    codec: &C,
  ) -> Result<(), WsProtocolError> {
    let bytes = codec.encode_vec(msg).map_err(EncodeError::from)?;
    let text = String::from_utf8(bytes)
      .map_err(|_| DecodeError::InvalidUtf8(Utf8Bytes::from_static("non-UTF-8 WS frame")))?;
    self
      .outbound
      .push_back(WsOutbound::SendText(utf8_from_string(text)));
    Ok(())
  }

  /// Marks the private WebSocket transport connected at `now_ms`.
  pub fn on_connected(&mut self, now_ms: u64) {
    self.connected = true;
    self.session_id = None;
    self.last_version = None;
    self.heartbeat.reset(now_ms);
    self.events.push_back(WsPrivateEvent::TransportConnected);
  }

  /// Marks the private WebSocket transport disconnected, resetting connection-local version state.
  pub fn on_disconnected(&mut self) {
    if !self.connected {
      return;
    }
    self.connected = false;
    self.session_id = None;
    self.last_version = None;
    self.events.push_back(WsPrivateEvent::Disconnected);
  }

  /// Processes an inbound UTF-8 JSON text frame received at `now_ms`.
  ///
  /// Automatically enqueues `{"type":"pong","time":"<same>"}` in reply to server application
  /// `ping` frames and tracks `content.version` ordering across `Snapshot` and incremental updates.
  pub fn on_text_frame<C: JsonCodec>(
    &mut self,
    now_ms: u64,
    text: &str,
    codec: &C,
  ) -> Result<(), WsProtocolError> {
    self.heartbeat.on_activity(now_ms);
    let trimmed = trim_ascii_whitespace(text.as_bytes());
    if trimmed.is_empty() {
      return Ok(());
    }
    let msg: WsPrivateMessage = codec.decode_slice(trimmed).map_err(DecodeError::from)?;
    match msg {
      WsPrivateMessage::Connected(c) => {
        self.session_id = Some(c.sid().clone());
        self.events.push_back(WsPrivateEvent::Connected(c));
      }
      WsPrivateMessage::Ping(ping) => {
        let pong = WsClientMessage::Pong(WsPong::from_ping(&ping));
        self.enqueue_client_msg(&pong, codec)?;
        self.events.push_back(WsPrivateEvent::ServerPing(ping));
      }
      WsPrivateMessage::Pong(pong) => {
        self.events.push_back(WsPrivateEvent::Pong(pong));
      }
      WsPrivateMessage::TradeEvent(ev) => {
        if let Some(acct) = ev.data().account().first() {
          self.observed_account_id = Some(acct.id());
        }
        let ver = ev.version();
        if ev.event().is_snapshot() {
          self.last_version = Some(ver);
        } else if let Some(prev) = self.last_version {
          if ver < prev {
            self
              .events
              .push_back(WsPrivateEvent::VersionRegression(VersionRegression::new(
                prev, ver,
              )));
          } else {
            let expected = prev.saturating_add(1);
            if ver > expected {
              self
                .events
                .push_back(WsPrivateEvent::VersionGap(SequenceGap::new(expected, ver)));
            }
            self.last_version = Some(ver);
          }
        } else {
          self.last_version = Some(ver);
        }
        self.events.push_back(WsPrivateEvent::TradeEvent(ev));
      }
      WsPrivateMessage::Error(err) => {
        return Err(WsProtocolError::ServerError(err));
      }
      _ => {}
    }
    Ok(())
  }

  /// Processes an inbound WebSocket transport Ping frame at `now_ms`, queuing a matching Pong.
  pub fn on_ping(&mut self, now_ms: u64, payload: &[u8]) {
    self.heartbeat.on_activity(now_ms);
    self
      .outbound
      .push_back(WsOutbound::SendPong(payload.to_vec()));
  }

  /// Processes an inbound WebSocket transport Pong frame at `now_ms`.
  #[inline]
  pub fn on_pong(&mut self, now_ms: u64) {
    self.heartbeat.on_activity(now_ms);
  }

  /// Advances keepalive timers at `now_ms`, emitting `{"type":"ping","time":"<now_ms>"}` or
  /// `WsOutbound::Reconnect`.
  pub fn on_tick(&mut self, now_ms: u64) {
    if !self.connected {
      return;
    }
    match self.heartbeat.tick(now_ms) {
      HeartbeatAction::None => {}
      HeartbeatAction::SendPing => self
        .outbound
        .push_back(WsOutbound::SendText(format_client_ping_frame(now_ms))),
      HeartbeatAction::Reconnect => self.outbound.push_back(WsOutbound::Reconnect),
    }
  }
}
