//! WebSocket v1 (`/api/v1/public/ws` and `/api/v1/private/ws`) wire models.
//!
//! edgeX V2 retains the `/api/v1/{public,private}/ws` paths for WebSocket connections
//! (`/api/v2/public/ws` returns HTTP 404).

use core::fmt;

use packvec::Utf8Bytes;
use vitrina::View;

use crate::{
  enums::ResponseCode,
  ids::{SessionId, TimestampMs},
};

/// Authenticated private WebSocket models (`/api/v1/private/ws`).
pub mod private;

/// Unauthenticated public market-data WebSocket models (`/api/v1/public/ws`).
pub mod public;

pub use private::*;
pub use public::*;

/// Canonical production WebSocket host (`wss://edgex-quote-prod-v2.edgex.exchange`).
pub const WS_MAINNET_BASE_URL: &str = "wss://edgex-quote-prod-v2.edgex.exchange";

/// Public WebSocket endpoint path (`/api/v1/public/ws`).
pub const PUBLIC_WS_PATH: &str = "/api/v1/public/ws";

/// Private WebSocket endpoint path (`/api/v1/private/ws`).
pub const PRIVATE_WS_PATH: &str = "/api/v1/private/ws";

/// Server connection handshake payload (`{"type": "connected", "sid": "...", "time"?: "..."}`).
///
/// Public WebSocket `connected` frames omit `time`; private WebSocket `connected` frames include
/// a quoted millisecond `time`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct WsConnected {
  /// Server-assigned session UUID (`sid`).
  sid: SessionId,
  /// Optional server connection timestamp in Unix milliseconds (present on private WS).
  #[view(option, default(value = None))]
  time: Option<TimestampMs>,
}

/// Server subscription confirmation (`{"type": "subscribed", "channel": "...", "request"?: "..."}`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), with(attrs(inline)), get(const, attrs(inline)))]
pub struct WsSubscribed {
  /// Confirmed channel topic name (for example, `"ticker.30000001"`).
  #[view(new(into), get(const = false))]
  channel: Utf8Bytes,
  /// Optional JSON echo of the original subscribe request emitted by live mainnet servers.
  #[view(option, default(value = None), get(const = false))]
  request: Option<Utf8Bytes>,
}

/// Server unsubscription confirmation (`{"type": "unsubscribed", "channel": "...", "request"?: "..."}`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), with(attrs(inline)), get(const, attrs(inline)))]
pub struct WsUnsubscribed {
  /// Unsubscribed channel topic name.
  #[view(new(into), get(const = false))]
  channel: Utf8Bytes,
  /// Optional JSON echo of the original unsubscribe request.
  #[view(option, default(value = None), get(const = false))]
  request: Option<Utf8Bytes>,
}

/// Application-level WebSocket heartbeat ping (`{"type": "ping", "time": "<ms>"}`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct WsPing {
  /// Millisecond heartbeat timestamp (quoted string on wire).
  time: TimestampMs,
}

/// Application-level WebSocket heartbeat pong (`{"type": "pong", "time": "<ms>"}`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct WsPong {
  /// Echoed millisecond heartbeat timestamp (quoted string on wire).
  time: TimestampMs,
}

impl WsPong {
  /// Builds a [`WsPong`] echoing the timestamp of a server [`WsPing`].
  #[inline]
  pub const fn from_ping(ping: &WsPing) -> Self {
    Self { time: ping.time }
  }
}

/// Server-emitted WebSocket error frame (`{"type": "error", ...}`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct WsError {
  /// Optional machine-readable error code.
  #[view(option, default(value = None))]
  code: Option<ResponseCode>,
  /// Optional human-readable error message.
  #[view(option, default(value = None), get(const = false))]
  msg: Option<Utf8Bytes>,
  /// Optional channel topic associated with the error.
  #[view(option, default(value = None), get(const = false))]
  channel: Option<Utf8Bytes>,
  /// Optional original client request payload echoed by the server.
  #[view(option, default(value = None), get(const = false))]
  request: Option<Utf8Bytes>,
  /// Optional server error detail string inside `content`.
  #[view(option, default(value = None), get(const = false))]
  content: Option<Utf8Bytes>,
}

impl fmt::Display for WsError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str("edgeX WebSocket error")?;
    if let Some(ref code) = self.code {
      write!(f, " [{code}]")?;
    }
    if let Some(ref msg) = self.msg
      && !msg.is_empty()
    {
      write!(f, ": {msg}")?;
    } else if let Some(ref content) = self.content
      && !content.is_empty()
    {
      write!(f, ": {content}")?;
    }
    if let Some(ref channel) = self.channel
      && !channel.is_empty()
    {
      write!(f, " (channel={channel})")?;
    }
    Ok(())
  }
}

impl core::error::Error for WsError {}

/// Client-to-server subscribe or unsubscribe request frame
/// (`{"type": "subscribe" | "unsubscribe", "channel": "..."}`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
pub struct WsSubscribeRequest {
  /// Target public channel topic name.
  #[view(get(const = false))]
  channel: Utf8Bytes,
  /// `false` for `"subscribe"`, `true` for `"unsubscribe"`.
  #[view(skip)]
  unsubscribe: bool,
}

impl WsSubscribeRequest {
  /// Creates a `"subscribe"` request for `channel`.
  #[inline]
  pub fn subscribe(channel: impl Into<Utf8Bytes>) -> Self {
    Self {
      channel: channel.into(),
      unsubscribe: false,
    }
  }

  /// Creates an `"unsubscribe"` request for `channel`.
  #[inline]
  pub fn unsubscribe(channel: impl Into<Utf8Bytes>) -> Self {
    Self {
      channel: channel.into(),
      unsubscribe: true,
    }
  }

  /// Creates a `"subscribe"` request from a typed [`WsChannel`].
  #[inline]
  pub fn subscribe_channel(channel: WsChannel) -> Self {
    Self {
      channel: channel.channel_name(),
      unsubscribe: false,
    }
  }

  /// Creates an `"unsubscribe"` request from a typed [`WsChannel`].
  #[inline]
  pub fn unsubscribe_channel(channel: WsChannel) -> Self {
    Self {
      channel: channel.channel_name(),
      unsubscribe: true,
    }
  }

  /// Returns `true` if this request is an `"unsubscribe"` frame.
  #[inline]
  pub const fn is_unsubscribe(&self) -> bool {
    self.unsubscribe
  }

  /// Returns the wire `"type"` tag (`"subscribe"` or `"unsubscribe"`).
  #[inline]
  pub const fn wire_type(&self) -> &'static str {
    if self.unsubscribe {
      "unsubscribe"
    } else {
      "subscribe"
    }
  }
}

/// Outbound client-to-server WebSocket message (`subscribe`, `unsubscribe`, `ping`, or `pong`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum WsClientMessage {
  /// Subscribe to a public channel (`{"type": "subscribe", "channel": "..."}`).
  Subscribe(Utf8Bytes),
  /// Unsubscribe from a public channel (`{"type": "unsubscribe", "channel": "..."}`).
  Unsubscribe(Utf8Bytes),
  /// Proactive client heartbeat (`{"type": "ping", "time": "<ms>"}`).
  Ping(WsPing),
  /// Heartbeat reply echoing a server ping (`{"type": "pong", "time": "<ms>"}`).
  Pong(WsPong),
}

impl WsClientMessage {
  /// Returns the top-level wire `"type"` tag for this outbound frame.
  #[inline]
  pub const fn wire_type(&self) -> &'static str {
    match self {
      Self::Subscribe(_) => "subscribe",
      Self::Unsubscribe(_) => "unsubscribe",
      Self::Ping(_) => "ping",
      Self::Pong(_) => "pong",
    }
  }
}

impl From<WsSubscribeRequest> for WsClientMessage {
  #[inline]
  fn from(req: WsSubscribeRequest) -> Self {
    if req.unsubscribe {
      Self::Unsubscribe(req.channel)
    } else {
      Self::Subscribe(req.channel)
    }
  }
}

impl From<WsPing> for WsClientMessage {
  #[inline]
  fn from(ping: WsPing) -> Self {
    Self::Ping(ping)
  }
}

impl From<WsPong> for WsClientMessage {
  #[inline]
  fn from(pong: WsPong) -> Self {
    Self::Pong(pong)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  #[cfg(not(feature = "strict-serde"))]
  use serde::de::IgnoredAny;
  use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error as DeError, MapAccess, Visitor},
    ser::SerializeMap,
  };

  impl Serialize for WsPing {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let mut map = serializer.serialize_map(Some(2))?;
      map.serialize_entry("type", "ping")?;
      map.serialize_entry("time", &self.time)?;
      map.end()
    }
  }

  impl<'de> Deserialize<'de> for WsPing {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct PingVisitor;

      impl<'de> Visitor<'de> for PingVisitor {
        type Value = WsPing;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a WebSocket ping frame object")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          let mut msg_type: Option<Utf8Bytes> = None;
          let mut time: Option<TimestampMs> = None;

          while let Some(key) = map.next_key::<Utf8Bytes>()? {
            match key.as_str() {
              "type" => {
                if msg_type.is_some() {
                  return Err(A::Error::duplicate_field("type"));
                }
                msg_type = Some(map.next_value()?);
              }
              "time" => {
                if time.is_some() {
                  return Err(A::Error::duplicate_field("time"));
                }
                time = Some(map.next_value()?);
              }
              unknown => {
                #[cfg(feature = "strict-serde")]
                return Err(A::Error::unknown_field(unknown, &["type", "time"]));
                #[cfg(not(feature = "strict-serde"))]
                {
                  let _ = unknown;
                  let _: IgnoredAny = map.next_value()?;
                }
              }
            }
          }

          let msg_type = msg_type.ok_or_else(|| A::Error::missing_field("type"))?;
          if msg_type.as_str() != "ping" {
            return Err(A::Error::unknown_variant(msg_type.as_str(), &["ping"]));
          }
          let time = time.ok_or_else(|| A::Error::missing_field("time"))?;
          Ok(WsPing { time })
        }
      }

      deserializer.deserialize_map(PingVisitor)
    }
  }

  impl Serialize for WsPong {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let mut map = serializer.serialize_map(Some(2))?;
      map.serialize_entry("type", "pong")?;
      map.serialize_entry("time", &self.time)?;
      map.end()
    }
  }

  impl<'de> Deserialize<'de> for WsPong {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct PongVisitor;

      impl<'de> Visitor<'de> for PongVisitor {
        type Value = WsPong;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a WebSocket pong frame object")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          let mut msg_type: Option<Utf8Bytes> = None;
          let mut time: Option<TimestampMs> = None;

          while let Some(key) = map.next_key::<Utf8Bytes>()? {
            match key.as_str() {
              "type" => {
                if msg_type.is_some() {
                  return Err(A::Error::duplicate_field("type"));
                }
                msg_type = Some(map.next_value()?);
              }
              "time" => {
                if time.is_some() {
                  return Err(A::Error::duplicate_field("time"));
                }
                time = Some(map.next_value()?);
              }
              unknown => {
                #[cfg(feature = "strict-serde")]
                return Err(A::Error::unknown_field(unknown, &["type", "time"]));
                #[cfg(not(feature = "strict-serde"))]
                {
                  let _ = unknown;
                  let _: IgnoredAny = map.next_value()?;
                }
              }
            }
          }

          let msg_type = msg_type.ok_or_else(|| A::Error::missing_field("type"))?;
          if msg_type.as_str() != "pong" {
            return Err(A::Error::unknown_variant(msg_type.as_str(), &["pong"]));
          }
          let time = time.ok_or_else(|| A::Error::missing_field("time"))?;
          Ok(WsPong { time })
        }
      }

      deserializer.deserialize_map(PongVisitor)
    }
  }

  impl Serialize for WsSubscribeRequest {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let mut map = serializer.serialize_map(Some(2))?;
      map.serialize_entry("type", self.wire_type())?;
      map.serialize_entry("channel", self.channel.as_str())?;
      map.end()
    }
  }

  impl<'de> Deserialize<'de> for WsSubscribeRequest {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct SubscribeVisitor;

      impl<'de> Visitor<'de> for SubscribeVisitor {
        type Value = WsSubscribeRequest;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a WebSocket subscribe or unsubscribe request object")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          let mut msg_type: Option<Utf8Bytes> = None;
          let mut channel: Option<Utf8Bytes> = None;

          while let Some(key) = map.next_key::<Utf8Bytes>()? {
            match key.as_str() {
              "type" => {
                if msg_type.is_some() {
                  return Err(A::Error::duplicate_field("type"));
                }
                msg_type = Some(map.next_value()?);
              }
              "channel" => {
                if channel.is_some() {
                  return Err(A::Error::duplicate_field("channel"));
                }
                channel = Some(map.next_value()?);
              }
              unknown => {
                #[cfg(feature = "strict-serde")]
                return Err(A::Error::unknown_field(unknown, &["type", "channel"]));
                #[cfg(not(feature = "strict-serde"))]
                {
                  let _ = unknown;
                  let _: IgnoredAny = map.next_value()?;
                }
              }
            }
          }

          let msg_type = msg_type.ok_or_else(|| A::Error::missing_field("type"))?;
          let unsubscribe = match msg_type.as_str() {
            "subscribe" => false,
            "unsubscribe" => true,
            other => {
              return Err(A::Error::unknown_variant(
                other,
                &["subscribe", "unsubscribe"],
              ));
            }
          };
          let channel = channel.ok_or_else(|| A::Error::missing_field("channel"))?;
          Ok(WsSubscribeRequest {
            channel,
            unsubscribe,
          })
        }
      }

      deserializer.deserialize_map(SubscribeVisitor)
    }
  }

  impl Serialize for WsClientMessage {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let mut map = serializer.serialize_map(Some(2))?;
      map.serialize_entry("type", self.wire_type())?;
      match self {
        Self::Subscribe(ch) | Self::Unsubscribe(ch) => {
          map.serialize_entry("channel", ch.as_str())?;
        }
        Self::Ping(ping) => map.serialize_entry("time", &ping.time)?,
        Self::Pong(pong) => map.serialize_entry("time", &pong.time)?,
      }
      map.end()
    }
  }

  impl<'de> Deserialize<'de> for WsClientMessage {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      const CLIENT_VARIANTS: &[&str] = &["subscribe", "unsubscribe", "ping", "pong"];

      struct ClientMessageVisitor;

      impl<'de> Visitor<'de> for ClientMessageVisitor {
        type Value = WsClientMessage;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("an outbound WebSocket client message object")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          let mut msg_type: Option<Utf8Bytes> = None;
          let mut channel: Option<Utf8Bytes> = None;
          let mut time: Option<TimestampMs> = None;

          while let Some(key) = map.next_key::<Utf8Bytes>()? {
            match key.as_str() {
              "type" => {
                if msg_type.is_some() {
                  return Err(A::Error::duplicate_field("type"));
                }
                msg_type = Some(map.next_value()?);
              }
              "channel" => {
                if channel.is_some() {
                  return Err(A::Error::duplicate_field("channel"));
                }
                channel = Some(map.next_value()?);
              }
              "time" => {
                if time.is_some() {
                  return Err(A::Error::duplicate_field("time"));
                }
                time = Some(map.next_value()?);
              }
              unknown => {
                #[cfg(feature = "strict-serde")]
                return Err(A::Error::unknown_field(
                  unknown,
                  &["type", "channel", "time"],
                ));
                #[cfg(not(feature = "strict-serde"))]
                {
                  let _ = unknown;
                  let _: IgnoredAny = map.next_value()?;
                }
              }
            }
          }

          let msg_type = msg_type.ok_or_else(|| A::Error::missing_field("type"))?;
          match msg_type.as_str() {
            "subscribe" => {
              #[cfg(feature = "strict-serde")]
              if time.is_some() {
                return Err(A::Error::unknown_field("time", &["type", "channel"]));
              }
              let channel = channel.ok_or_else(|| A::Error::missing_field("channel"))?;
              Ok(WsClientMessage::Subscribe(channel))
            }
            "unsubscribe" => {
              #[cfg(feature = "strict-serde")]
              if time.is_some() {
                return Err(A::Error::unknown_field("time", &["type", "channel"]));
              }
              let channel = channel.ok_or_else(|| A::Error::missing_field("channel"))?;
              Ok(WsClientMessage::Unsubscribe(channel))
            }
            "ping" => {
              #[cfg(feature = "strict-serde")]
              if channel.is_some() {
                return Err(A::Error::unknown_field("channel", &["type", "time"]));
              }
              let time = time.ok_or_else(|| A::Error::missing_field("time"))?;
              Ok(WsClientMessage::Ping(WsPing { time }))
            }
            "pong" => {
              #[cfg(feature = "strict-serde")]
              if channel.is_some() {
                return Err(A::Error::unknown_field("channel", &["type", "time"]));
              }
              let time = time.ok_or_else(|| A::Error::missing_field("time"))?;
              Ok(WsClientMessage::Pong(WsPong { time }))
            }
            other => Err(A::Error::unknown_variant(other, CLIENT_VARIANTS)),
          }
        }
      }

      deserializer.deserialize_map(ClientMessageVisitor)
    }
  }
};
