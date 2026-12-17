//! Transport-blind Public WebSocket (`/api/v1/public/ws`) session state machine built on
//! `tidecurl_utils`.

use core::fmt::Write as _;
use std::{boxed::Box, collections::VecDeque, string::String, vec::Vec};

use edgecurl_types::{
  SessionId, Utf8Bytes,
  ws::{
    TypedQuoteEvent, WsChannel, WsClientMessage, WsConnected, WsPing, WsPong, WsPublicMessage,
    WsSubscribed, WsUnsubscribed,
  },
};
use tidecurl_utils::{
  HeartbeatAction, HeartbeatConfig, HeartbeatTracker, JsonCodec, SubscriptionSet,
  http::trim_ascii_whitespace, utf8_from_string,
};
use vitrina::View;

use crate::error::{DecodeError, EncodeError, WsProtocolError};

pub(crate) fn format_client_ping_frame(now_ms: u64) -> Utf8Bytes {
  let mut out = String::with_capacity(48);
  let _ = write!(out, r#"{{"type":"ping","time":"{now_ms}"}}"#);
  utf8_from_string(out)
}

/// Outbound transport action emitted by [`WsPublicSession`] and `WsPrivateSession`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsOutbound {
  /// Send a UTF-8 JSON text frame (`subscribe`, `unsubscribe`, `ping`, or `pong`).
  SendText(Utf8Bytes),
  /// Send a WebSocket protocol Pong frame echoing the server's transport Ping payload.
  SendPong(Vec<u8>),
  /// Close the current transport socket and reconnect (pong timeout).
  Reconnect,
}

/// Shared heartbeat configuration for edgeX WebSocket sessions.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  view = copy,
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct WsSessionConfig {
  /// Client application `{"type":"ping","time":"<ms>"}` / `{"type":"pong",...}` heartbeat timing.
  #[view(new(init(value = HeartbeatConfig::new())))]
  heartbeat: HeartbeatConfig,
}

impl Default for WsSessionConfig {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

/// Inbound protocol event emitted by [`WsPublicSession`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsPublicEvent {
  /// Transport connected and desired channel subscriptions queued for replay.
  TransportConnected,
  /// Transport disconnected; desired subscriptions retained for automatic reconnect replay.
  Disconnected,
  /// Server sent its initial `{"type":"connected","sid":"..."}` handshake.
  Connected(WsConnected),
  /// Server confirmed subscription to a public channel.
  Subscribed(WsSubscribed),
  /// Server confirmed unsubscription from a public channel.
  Unsubscribed(WsUnsubscribed),
  /// Server sent an application `ping` (a matching `pong` frame has already been enqueued).
  ServerPing(WsPing),
  /// Server replied to a client application `ping` with `pong`.
  Pong(WsPong),
  /// Decoded public market-data `quote-event` (`metadata`, `ticker`, `depth`, `trades`, `kline`,
  /// `fundingRate`).
  QuoteEvent(Box<TypedQuoteEvent>),
}

/// Deterministic, clock-free Sans-I/O session state machine for edgeX's Public WebSocket
/// (`/api/v1/public/ws`).
#[derive(Debug, Clone)]
pub struct WsPublicSession {
  config: WsSessionConfig,
  connected: bool,
  session_id: Option<SessionId>,
  heartbeat: HeartbeatTracker,
  subscriptions: SubscriptionSet<Utf8Bytes>,
  outbound: VecDeque<WsOutbound>,
  events: VecDeque<WsPublicEvent>,
}

impl WsPublicSession {
  /// Creates a new disconnected [`WsPublicSession`] with `config`.
  #[inline]
  pub const fn new(config: WsSessionConfig) -> Self {
    Self {
      config,
      connected: false,
      session_id: None,
      heartbeat: HeartbeatTracker::new(config.heartbeat(), 0),
      subscriptions: SubscriptionSet::new(),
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

  /// Returns all desired channel topic names (retained across disconnects for replay).
  #[inline]
  pub fn desired_channels(&self) -> &[Utf8Bytes] {
    self.subscriptions.desired()
  }

  /// Returns channel topic names confirmed by server `subscribed` frames on this connection.
  #[inline]
  pub fn confirmed_channels(&self) -> &[Utf8Bytes] {
    self.subscriptions.confirmed()
  }

  /// Pops the next outbound transport action, if any.
  #[inline]
  pub fn poll_outbound(&mut self) -> Option<WsOutbound> {
    self.outbound.pop_front()
  }

  /// Pops the next decoded inbound protocol event, if any.
  #[inline]
  pub fn poll_event(&mut self) -> Option<WsPublicEvent> {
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

  /// Marks the transport connected at `now_ms` and replays all desired subscriptions.
  pub fn on_connected<C: JsonCodec>(
    &mut self,
    now_ms: u64,
    codec: &C,
  ) -> Result<(), WsProtocolError> {
    self.connected = true;
    self.session_id = None;
    self.heartbeat.reset(now_ms);
    self.subscriptions.on_disconnected();
    self.events.push_back(WsPublicEvent::TransportConnected);

    let desired: Vec<Utf8Bytes> = self.subscriptions.desired().to_vec();
    for channel in desired {
      self.enqueue_client_msg(&WsClientMessage::Subscribe(channel), codec)?;
    }
    Ok(())
  }

  /// Marks the transport disconnected while retaining desired subscriptions for reconnect replay.
  pub fn on_disconnected(&mut self) {
    if !self.connected {
      return;
    }
    self.connected = false;
    self.session_id = None;
    self.subscriptions.on_disconnected();
    self.events.push_back(WsPublicEvent::Disconnected);
  }

  /// Subscribes to a typed public [`WsChannel`], queuing `{"type":"subscribe","channel":"..."}`
  /// immediately if connected. Returns `Ok(true)` if newly added.
  #[inline]
  pub fn subscribe_channel<C: JsonCodec>(
    &mut self,
    channel: WsChannel,
    codec: &C,
  ) -> Result<bool, WsProtocolError> {
    self.subscribe_raw(channel.channel_name(), codec)
  }

  /// Subscribes to a raw channel topic name, queuing a `subscribe` frame immediately if connected.
  pub fn subscribe_raw<C: JsonCodec>(
    &mut self,
    channel: impl Into<Utf8Bytes>,
    codec: &C,
  ) -> Result<bool, WsProtocolError> {
    let channel = channel.into();
    if channel.is_empty() {
      return Err(WsProtocolError::Encode(EncodeError::InvalidParameter(
        Utf8Bytes::from_static("WebSocket channel name must not be empty"),
      )));
    }
    if self.subscriptions.is_desired(&channel) {
      return Ok(false);
    }
    self.subscriptions.add_desired(channel.clone());
    if self.connected {
      self.enqueue_client_msg(&WsClientMessage::Subscribe(channel), codec)?;
    }
    Ok(true)
  }

  /// Unsubscribes from a typed public [`WsChannel`].
  #[inline]
  pub fn unsubscribe_channel<C: JsonCodec>(
    &mut self,
    channel: WsChannel,
    codec: &C,
  ) -> Result<bool, WsProtocolError> {
    self.unsubscribe_raw(channel.channel_name().as_str(), codec)
  }

  /// Unsubscribes from a raw channel topic name, queuing `unsubscribe` immediately if connected.
  pub fn unsubscribe_raw<C: JsonCodec>(
    &mut self,
    channel: &str,
    codec: &C,
  ) -> Result<bool, WsProtocolError> {
    let key = Utf8Bytes::copy_from_str(channel);
    let Some(removed) = self.subscriptions.remove_desired(&key) else {
      return Ok(false);
    };
    if self.connected {
      self.enqueue_client_msg(&WsClientMessage::Unsubscribe(removed), codec)?;
    }
    Ok(true)
  }

  /// Processes an inbound UTF-8 JSON text frame received at `now_ms`.
  ///
  /// Automatically enqueues `{"type":"pong","time":"<same>"}` in reply to server application
  /// `ping` frames.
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
    let msg: WsPublicMessage = codec.decode_slice(trimmed).map_err(DecodeError::from)?;
    match msg {
      WsPublicMessage::Connected(c) => {
        self.session_id = Some(c.sid().clone());
        self.events.push_back(WsPublicEvent::Connected(c));
      }
      WsPublicMessage::Subscribed(s) => {
        self
          .subscriptions
          .mark_confirmed(Utf8Bytes::copy_from_str(s.channel()));
        self.events.push_back(WsPublicEvent::Subscribed(s));
      }
      WsPublicMessage::Unsubscribed(u) => {
        self
          .subscriptions
          .mark_unconfirmed(&Utf8Bytes::copy_from_str(u.channel()));
        self.events.push_back(WsPublicEvent::Unsubscribed(u));
      }
      WsPublicMessage::QuoteEvent(ev) => {
        self
          .events
          .push_back(WsPublicEvent::QuoteEvent(Box::new(ev)));
      }
      WsPublicMessage::Ping(ping) => {
        let pong = WsClientMessage::Pong(WsPong::from_ping(&ping));
        self.enqueue_client_msg(&pong, codec)?;
        self.events.push_back(WsPublicEvent::ServerPing(ping));
      }
      WsPublicMessage::Pong(pong) => {
        self.events.push_back(WsPublicEvent::Pong(pong));
      }
      WsPublicMessage::Error(err) => {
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
