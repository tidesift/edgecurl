//! Public market-data WebSocket models (`/api/v1/public/ws`).

use core::fmt;
use std::boxed::Box;

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use super::{
  WsConnected, WsError, WsPing, WsPong, WsSubscribeRequest, WsSubscribed, WsUnsubscribed,
};
use crate::{
  enums::{DepthLevel, KlineInterval, KlinePriceType, WsDataType},
  ids::ContractId,
  rest::{
    meta::MetaData,
    quote::{FundingRate, Kline, OrderBook, PublicTrade, Ticker},
  },
};

/// Parameters for a public WebSocket order book channel (`depth.{contractId}.{15|200}`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(
  view = copy,
  new(const, attrs(inline)),
  get(const, attrs(inline))
)]
pub struct WsDepthChannel {
  /// Target perpetual contract ID.
  contract_id: ContractId,
  /// Order book depth level (`15` or `200`).
  level: DepthLevel,
}

/// Parameters for a public WebSocket K-line channel (`kline.{priceType}.{contractId}.{interval}`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(
  view = copy,
  new(const, attrs(inline)),
  get(const, attrs(inline))
)]
pub struct WsKlineChannel {
  /// Candlestick price source (`LAST_PRICE`, `ORACLE_PRICE`, `INDEX_PRICE`, etc.).
  price_type: KlinePriceType,
  /// Target perpetual contract ID.
  contract_id: ContractId,
  /// Candlestick bar interval (`MINUTE_1`, `HOUR_1`, `DAY_1`, etc.).
  interval: KlineInterval,
}

/// Typed public WebSocket channel descriptor for `/api/v1/public/ws`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(
  view = copy,
  is(attrs(inline)),
  unwrap(attrs(inline)),
  try_unwrap(attrs(inline))
)]
#[non_exhaustive]
pub enum WsChannel {
  /// Global exchange metadata updates (`metadata`).
  Metadata,
  /// Single-contract ticker stream (`ticker.{contractId}`).
  Ticker(ContractId),
  /// All-markets 1-second overview ticker stream (`ticker.all.1s`).
  TickerAll1s,
  /// L2 order book stream (`depth.{contractId}.{15|200}`).
  Depth(WsDepthChannel),
  /// Public executed trades stream (`trades.{contractId}`).
  Trades(ContractId),
  /// Candlestick stream (`kline.{priceType}.{contractId}.{interval}`).
  Kline(WsKlineChannel),
  /// Single-contract funding rate stream (`fundingRate.{contractId}`).
  FundingRate(ContractId),
  /// All-markets funding rate stream (`fundingRate.all`).
  FundingRateAll,
}

impl WsChannel {
  /// Convenience constructor for `depth.{contract_id}.{level}`.
  #[inline]
  pub const fn depth(contract_id: ContractId, level: DepthLevel) -> Self {
    Self::Depth(WsDepthChannel::new(contract_id, level))
  }

  /// Convenience constructor for `kline.{price_type}.{contract_id}.{interval}`.
  #[inline]
  pub const fn kline(
    price_type: KlinePriceType,
    contract_id: ContractId,
    interval: KlineInterval,
  ) -> Self {
    Self::Kline(WsKlineChannel::new(price_type, contract_id, interval))
  }

  /// Renders the canonical edgeX channel topic string.
  pub fn channel_name(&self) -> Utf8Bytes {
    match self {
      Self::Metadata => Utf8Bytes::from_static("metadata"),
      Self::Ticker(id) => packvec::format_utf8bytes!("ticker.{id}"),
      Self::TickerAll1s => Utf8Bytes::from_static("ticker.all.1s"),
      Self::Depth(cfg) => {
        packvec::format_utf8bytes!("depth.{}.{}", cfg.contract_id(), cfg.level().as_str())
      }
      Self::Trades(id) => packvec::format_utf8bytes!("trades.{id}"),
      Self::Kline(cfg) => packvec::format_utf8bytes!(
        "kline.{}.{}.{}",
        cfg.price_type().as_str(),
        cfg.contract_id(),
        cfg.interval().as_str()
      ),
      Self::FundingRate(id) => packvec::format_utf8bytes!("fundingRate.{id}"),
      Self::FundingRateAll => Utf8Bytes::from_static("fundingRate.all"),
    }
  }

  /// Builds a `"subscribe"` request for this channel.
  #[inline]
  pub fn to_subscribe_request(self) -> WsSubscribeRequest {
    WsSubscribeRequest::subscribe_channel(self)
  }

  /// Builds an `"unsubscribe"` request for this channel.
  #[inline]
  pub fn to_unsubscribe_request(self) -> WsSubscribeRequest {
    WsSubscribeRequest::unsubscribe_channel(self)
  }
}

impl fmt::Display for WsChannel {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::Metadata => f.write_str("metadata"),
      Self::Ticker(id) => write!(f, "ticker.{id}"),
      Self::TickerAll1s => f.write_str("ticker.all.1s"),
      Self::Depth(cfg) => write!(f, "depth.{}.{}", cfg.contract_id(), cfg.level().as_str()),
      Self::Trades(id) => write!(f, "trades.{id}"),
      Self::Kline(cfg) => write!(
        f,
        "kline.{}.{}.{}",
        cfg.price_type().as_str(),
        cfg.contract_id(),
        cfg.interval().as_str()
      ),
      Self::FundingRate(id) => write!(f, "fundingRate.{id}"),
      Self::FundingRateAll => f.write_str("fundingRate.all"),
    }
  }
}

/// Generic `quote-event.content` container parameterized by the concrete channel item type `T`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(
  feature = "serde",
  serde(rename_all = "camelCase", bound(deserialize = "T: Deserialize<'de>"))
)]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct QuoteEventContent<T> {
  /// Subscribed channel topic name (for example, `"depth.30000001.15"`).
  #[view(get(const = false))]
  channel: Utf8Bytes,
  /// Update stage (`Snapshot` or `Changed` / `changed`).
  data_type: WsDataType,
  /// Batch of market-data records for this channel.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  data: ThinVec<T>,
}

impl<T> QuoteEventContent<T> {
  /// Consumes `self` and returns the underlying data slice.
  #[inline]
  pub fn into_data(self) -> ThinVec<T> {
    self.data
  }
}

/// Discriminated `quote-event.content.data` payload selected by the channel prefix.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum QuoteEventPayload {
  /// Exchange metadata records (`metadata`).
  Metadata(ThinVec<MetaData>),
  /// 24-hour market ticker records (`ticker.{contractId}` / `ticker.all.1s`).
  Ticker(ThinVec<Ticker>),
  /// Order book snapshots or diffs (`depth.{contractId}.{15|200}`).
  Depth(ThinVec<OrderBook>),
  /// Public executed trade ticks (`trades.{contractId}`).
  Trades(ThinVec<PublicTrade>),
  /// Candlestick bars (`kline.{priceType}.{contractId}.{interval}`).
  Kline(ThinVec<Kline>),
  /// Funding rate observations (`fundingRate.{contractId}` / `fundingRate.all`).
  FundingRate(ThinVec<FundingRate>),
}

impl QuoteEventPayload {
  /// Returns the canonical channel prefix associated with this payload variant.
  #[inline]
  pub const fn channel_prefix(&self) -> &'static str {
    match self {
      Self::Metadata(_) => "metadata",
      Self::Ticker(_) => "ticker",
      Self::Depth(_) => "depth",
      Self::Trades(_) => "trades",
      Self::Kline(_) => "kline",
      Self::FundingRate(_) => "fundingRate",
    }
  }

  /// Returns the number of items in the underlying data batch.
  #[inline]
  pub fn len(&self) -> usize {
    match self {
      Self::Metadata(v) => v.len(),
      Self::Ticker(v) => v.len(),
      Self::Depth(v) => v.len(),
      Self::Trades(v) => v.len(),
      Self::Kline(v) => v.len(),
      Self::FundingRate(v) => v.len(),
    }
  }

  /// Returns `true` if the underlying data batch contains no items.
  #[inline]
  pub fn is_empty(&self) -> bool {
    self.len() == 0
  }
}

/// Typed `quote-event.content` pairing the channel topic, snapshot/delta stage, and decoded
/// [`QuoteEventPayload`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
pub struct TypedQuoteEvent {
  /// Full channel topic string (for example, `"depth.30000001.15"`).
  #[view(get(const = false))]
  channel: Utf8Bytes,
  /// Update stage (`Snapshot` or `Changed`).
  data_type: WsDataType,
  /// Channel-dispatched market-data payload.
  payload: QuoteEventPayload,
}

impl TypedQuoteEvent {
  /// Creates a [`TypedQuoteEvent`] from its channel, update stage, and typed payload.
  #[inline]
  pub fn new(
    channel: impl Into<Utf8Bytes>,
    data_type: WsDataType,
    payload: QuoteEventPayload,
  ) -> Self {
    Self {
      channel: channel.into(),
      data_type,
      payload,
    }
  }

  /// Consumes `self` and returns the inner [`QuoteEventPayload`].
  #[inline]
  pub fn into_payload(self) -> QuoteEventPayload {
    self.payload
  }
}

/// Server-to-client message frame delivered on `/api/v1/public/ws`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum WsPublicMessage {
  /// Initial connection handshake (`"connected"`).
  Connected(WsConnected),
  /// Subscription acknowledgement (`"subscribed"`).
  Subscribed(WsSubscribed),
  /// Unsubscription acknowledgement (`"unsubscribed"`).
  Unsubscribed(WsUnsubscribed),
  /// Market-data push (`"quote-event"`).
  QuoteEvent(TypedQuoteEvent),
  /// Server application-level heartbeat ping (`"ping"`).
  Ping(WsPing),
  /// Server application-level heartbeat pong (`"pong"`).
  Pong(WsPong),
  /// Channel or request error (`"error"`).
  Error(Box<WsError>),
}

impl WsPublicMessage {
  /// Returns the wire `"type"` tag for this server message.
  #[inline]
  pub const fn wire_type(&self) -> &'static str {
    match self {
      Self::Connected(_) => "connected",
      Self::Subscribed(_) => "subscribed",
      Self::Unsubscribed(_) => "unsubscribed",
      Self::QuoteEvent(_) => "quote-event",
      Self::Ping(_) => "ping",
      Self::Pong(_) => "pong",
      Self::Error(_) => "error",
    }
  }
}

#[cfg(feature = "serde")]
const _: () = {
  #[cfg(not(feature = "strict-serde"))]
  use serde::de::IgnoredAny;
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, MapAccess, Visitor},
    ser::SerializeMap,
  };

  use crate::{
    enums::ResponseCode,
    ids::{SessionId, TimestampMs},
    utils::serde::BufferedValue,
  };

  const QUOTE_CHANNELS: &[&str] = &[
    "metadata",
    "ticker",
    "depth",
    "trades",
    "kline",
    "fundingRate",
  ];

  const PUBLIC_MSG_VARIANTS: &[&str] = &[
    "connected",
    "subscribed",
    "unsubscribed",
    "quote-event",
    "ping",
    "pong",
    "error",
  ];

  #[inline]
  fn channel_prefix(channel: &str) -> &str {
    channel.split('.').next().unwrap_or(channel)
  }

  fn decode_buffered_payload<E: DeError>(
    channel: &str,
    raw: BufferedValue,
  ) -> Result<QuoteEventPayload, E> {
    match channel_prefix(channel) {
      "metadata" => Ok(QuoteEventPayload::Metadata(raw.deserialize_into()?)),
      "ticker" => Ok(QuoteEventPayload::Ticker(raw.deserialize_into()?)),
      "depth" => Ok(QuoteEventPayload::Depth(raw.deserialize_into()?)),
      "trades" => Ok(QuoteEventPayload::Trades(raw.deserialize_into()?)),
      "kline" => Ok(QuoteEventPayload::Kline(raw.deserialize_into()?)),
      "fundingRate" => Ok(QuoteEventPayload::FundingRate(raw.deserialize_into()?)),
      other => Err(E::unknown_variant(other, QUOTE_CHANNELS)),
    }
  }

  impl Serialize for TypedQuoteEvent {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let mut map = serializer.serialize_map(Some(3))?;
      map.serialize_entry("channel", self.channel.as_str())?;
      map.serialize_entry("dataType", &self.data_type)?;
      match &self.payload {
        QuoteEventPayload::Metadata(v) => map.serialize_entry("data", v)?,
        QuoteEventPayload::Ticker(v) => map.serialize_entry("data", v)?,
        QuoteEventPayload::Depth(v) => map.serialize_entry("data", v)?,
        QuoteEventPayload::Trades(v) => map.serialize_entry("data", v)?,
        QuoteEventPayload::Kline(v) => map.serialize_entry("data", v)?,
        QuoteEventPayload::FundingRate(v) => map.serialize_entry("data", v)?,
      }
      map.end()
    }
  }

  impl<'de> Deserialize<'de> for TypedQuoteEvent {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct TypedQuoteEventVisitor;

      impl<'de> Visitor<'de> for TypedQuoteEventVisitor {
        type Value = TypedQuoteEvent;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a quote-event content object with `channel`, `dataType`, and `data`")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          let mut channel: Option<Utf8Bytes> = None;
          let mut data_type: Option<WsDataType> = None;
          let mut payload: Option<QuoteEventPayload> = None;
          let mut raw_data: Option<BufferedValue> = None;

          while let Some(key) = map.next_key::<Utf8Bytes>()? {
            match key.as_str() {
              "channel" => {
                if channel.is_some() {
                  return Err(A::Error::duplicate_field("channel"));
                }
                channel = Some(map.next_value()?);
              }
              "dataType" => {
                if data_type.is_some() {
                  return Err(A::Error::duplicate_field("dataType"));
                }
                data_type = Some(map.next_value()?);
              }
              "data" => {
                if payload.is_some() || raw_data.is_some() {
                  return Err(A::Error::duplicate_field("data"));
                }
                if let Some(ref ch) = channel {
                  let parsed = match channel_prefix(ch.as_str()) {
                    "metadata" => QuoteEventPayload::Metadata(map.next_value()?),
                    "ticker" => QuoteEventPayload::Ticker(map.next_value()?),
                    "depth" => QuoteEventPayload::Depth(map.next_value()?),
                    "trades" => QuoteEventPayload::Trades(map.next_value()?),
                    "kline" => QuoteEventPayload::Kline(map.next_value()?),
                    "fundingRate" => QuoteEventPayload::FundingRate(map.next_value()?),
                    other => return Err(A::Error::unknown_variant(other, QUOTE_CHANNELS)),
                  };
                  payload = Some(parsed);
                } else {
                  raw_data = Some(map.next_value()?);
                }
              }
              unknown => {
                #[cfg(feature = "strict-serde")]
                return Err(A::Error::unknown_field(
                  unknown,
                  &["channel", "dataType", "data"],
                ));
                #[cfg(not(feature = "strict-serde"))]
                {
                  let _ = unknown;
                  let _: IgnoredAny = map.next_value()?;
                }
              }
            }
          }

          let channel = channel.ok_or_else(|| A::Error::missing_field("channel"))?;
          let data_type = data_type.ok_or_else(|| A::Error::missing_field("dataType"))?;
          let payload = match (payload, raw_data) {
            (Some(p), None) => p,
            (None, Some(raw)) => decode_buffered_payload(channel.as_str(), raw)?,
            (None, None) => return Err(A::Error::missing_field("data")),
            (Some(_), Some(_)) => unreachable!(),
          };

          Ok(TypedQuoteEvent {
            channel,
            data_type,
            payload,
          })
        }
      }

      deserializer.deserialize_map(TypedQuoteEventVisitor)
    }
  }

  impl Serialize for WsPublicMessage {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      match self {
        Self::Connected(c) => {
          let len = if c.time().is_some() { 3 } else { 2 };
          let mut map = serializer.serialize_map(Some(len))?;
          map.serialize_entry("type", "connected")?;
          map.serialize_entry("sid", c.sid())?;
          if let Some(time) = c.time() {
            map.serialize_entry("time", &time)?;
          }
          map.end()
        }
        Self::Subscribed(s) => {
          let len = if s.request().is_some() { 3 } else { 2 };
          let mut map = serializer.serialize_map(Some(len))?;
          map.serialize_entry("type", "subscribed")?;
          map.serialize_entry("channel", s.channel())?;
          if let Some(req) = s.request() {
            map.serialize_entry("request", req)?;
          }
          map.end()
        }
        Self::Unsubscribed(u) => {
          let len = if u.request().is_some() { 3 } else { 2 };
          let mut map = serializer.serialize_map(Some(len))?;
          map.serialize_entry("type", "unsubscribed")?;
          map.serialize_entry("channel", u.channel())?;
          if let Some(req) = u.request() {
            map.serialize_entry("request", req)?;
          }
          map.end()
        }
        Self::QuoteEvent(ev) => {
          let mut map = serializer.serialize_map(Some(3))?;
          map.serialize_entry("type", "quote-event")?;
          map.serialize_entry("channel", ev.channel())?;
          map.serialize_entry("content", ev)?;
          map.end()
        }
        Self::Ping(p) => p.serialize(serializer),
        Self::Pong(p) => p.serialize(serializer),
        Self::Error(err) => {
          let mut len = 1;
          if err.code().is_some() {
            len += 1;
          }
          if err.msg().is_some() {
            len += 1;
          }
          if err.channel().is_some() {
            len += 1;
          }
          if err.request().is_some() {
            len += 1;
          }
          if err.content().is_some() {
            len += 1;
          }
          let mut map = serializer.serialize_map(Some(len))?;
          map.serialize_entry("type", "error")?;
          if let Some(code) = err.code() {
            map.serialize_entry("code", code)?;
          }
          if let Some(msg) = err.msg() {
            map.serialize_entry("msg", msg)?;
          }
          if let Some(channel) = err.channel() {
            map.serialize_entry("channel", channel)?;
          }
          if let Some(request) = err.request() {
            map.serialize_entry("request", request)?;
          }
          if let Some(content) = err.content() {
            map.serialize_entry("content", content)?;
          }
          map.end()
        }
      }
    }
  }

  impl<'de> Deserialize<'de> for WsPublicMessage {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct PublicMessageVisitor;

      impl<'de> Visitor<'de> for PublicMessageVisitor {
        type Value = WsPublicMessage;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a public WebSocket server message object")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          let mut msg_type: Option<Utf8Bytes> = None;
          let mut sid: Option<SessionId> = None;
          let mut time: Option<Option<TimestampMs>> = None;
          let mut channel: Option<Utf8Bytes> = None;
          let mut request: Option<Option<Utf8Bytes>> = None;
          let mut code: Option<Option<ResponseCode>> = None;
          let mut msg: Option<Option<Utf8Bytes>> = None;
          let mut quote_event: Option<TypedQuoteEvent> = None;
          let mut error_content: Option<Option<Utf8Bytes>> = None;
          let mut raw_content: Option<BufferedValue> = None;

          while let Some(key) = map.next_key::<Utf8Bytes>()? {
            match key.as_str() {
              "type" => {
                if msg_type.is_some() {
                  return Err(A::Error::duplicate_field("type"));
                }
                msg_type = Some(map.next_value()?);
              }
              "sid" => {
                if sid.is_some() {
                  return Err(A::Error::duplicate_field("sid"));
                }
                sid = Some(map.next_value()?);
              }
              "time" => {
                if time.is_some() {
                  return Err(A::Error::duplicate_field("time"));
                }
                time = Some(map.next_value()?);
              }
              "channel" => {
                if channel.is_some() {
                  return Err(A::Error::duplicate_field("channel"));
                }
                channel = Some(map.next_value()?);
              }
              "request" => {
                if request.is_some() {
                  return Err(A::Error::duplicate_field("request"));
                }
                request = Some(map.next_value()?);
              }
              "code" => {
                if code.is_some() {
                  return Err(A::Error::duplicate_field("code"));
                }
                code = Some(map.next_value()?);
              }
              "msg" | "message" => {
                if msg.is_some() {
                  return Err(A::Error::duplicate_field("msg"));
                }
                msg = Some(map.next_value()?);
              }
              "content" => {
                if quote_event.is_some() || error_content.is_some() || raw_content.is_some() {
                  return Err(A::Error::duplicate_field("content"));
                }
                if let Some(ref ty) = msg_type {
                  match ty.as_str() {
                    "quote-event" => {
                      quote_event = Some(map.next_value()?);
                    }
                    "error" => {
                      error_content = Some(map.next_value()?);
                    }
                    _ => {
                      #[cfg(feature = "strict-serde")]
                      return Err(A::Error::unknown_field("content", &["type"]));
                      #[cfg(not(feature = "strict-serde"))]
                      {
                        let _: IgnoredAny = map.next_value()?;
                      }
                    }
                  }
                } else {
                  raw_content = Some(map.next_value()?);
                }
              }
              unknown => {
                #[cfg(feature = "strict-serde")]
                return Err(A::Error::unknown_field(
                  unknown,
                  &[
                    "type", "sid", "time", "channel", "request", "code", "msg", "content",
                  ],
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
            "connected" => {
              #[cfg(feature = "strict-serde")]
              {
                const FIELDS: &[&str] = &["type", "sid", "time"];
                if channel.is_some() {
                  return Err(A::Error::unknown_field("channel", FIELDS));
                }
                if request.is_some() {
                  return Err(A::Error::unknown_field("request", FIELDS));
                }
                if code.is_some() {
                  return Err(A::Error::unknown_field("code", FIELDS));
                }
                if msg.is_some() {
                  return Err(A::Error::unknown_field("msg", FIELDS));
                }
                if quote_event.is_some() || error_content.is_some() || raw_content.is_some() {
                  return Err(A::Error::unknown_field("content", FIELDS));
                }
              }
              let sid = sid.ok_or_else(|| A::Error::missing_field("sid"))?;
              let mut connected = WsConnected::new(sid);
              if let Some(ts) = time.flatten() {
                connected = connected.with_time(ts);
              }
              Ok(WsPublicMessage::Connected(connected))
            }
            "subscribed" => {
              #[cfg(feature = "strict-serde")]
              {
                const FIELDS: &[&str] = &["type", "channel", "request"];
                if sid.is_some() {
                  return Err(A::Error::unknown_field("sid", FIELDS));
                }
                if time.is_some() {
                  return Err(A::Error::unknown_field("time", FIELDS));
                }
                if code.is_some() {
                  return Err(A::Error::unknown_field("code", FIELDS));
                }
                if msg.is_some() {
                  return Err(A::Error::unknown_field("msg", FIELDS));
                }
                if quote_event.is_some() || error_content.is_some() || raw_content.is_some() {
                  return Err(A::Error::unknown_field("content", FIELDS));
                }
              }
              let channel = channel.ok_or_else(|| A::Error::missing_field("channel"))?;
              let mut sub = WsSubscribed::new(channel);
              if let Some(req) = request.flatten() {
                sub = sub.with_request(req);
              }
              Ok(WsPublicMessage::Subscribed(sub))
            }
            "unsubscribed" => {
              #[cfg(feature = "strict-serde")]
              {
                const FIELDS: &[&str] = &["type", "channel", "request"];
                if sid.is_some() {
                  return Err(A::Error::unknown_field("sid", FIELDS));
                }
                if time.is_some() {
                  return Err(A::Error::unknown_field("time", FIELDS));
                }
                if code.is_some() {
                  return Err(A::Error::unknown_field("code", FIELDS));
                }
                if msg.is_some() {
                  return Err(A::Error::unknown_field("msg", FIELDS));
                }
                if quote_event.is_some() || error_content.is_some() || raw_content.is_some() {
                  return Err(A::Error::unknown_field("content", FIELDS));
                }
              }
              let channel = channel.ok_or_else(|| A::Error::missing_field("channel"))?;
              let mut unsub = WsUnsubscribed::new(channel);
              if let Some(req) = request.flatten() {
                unsub = unsub.with_request(req);
              }
              Ok(WsPublicMessage::Unsubscribed(unsub))
            }
            "quote-event" => {
              #[cfg(feature = "strict-serde")]
              {
                const FIELDS: &[&str] = &["type", "channel", "content"];
                if sid.is_some() {
                  return Err(A::Error::unknown_field("sid", FIELDS));
                }
                if time.is_some() {
                  return Err(A::Error::unknown_field("time", FIELDS));
                }
                if request.is_some() {
                  return Err(A::Error::unknown_field("request", FIELDS));
                }
                if code.is_some() {
                  return Err(A::Error::unknown_field("code", FIELDS));
                }
                if msg.is_some() {
                  return Err(A::Error::unknown_field("msg", FIELDS));
                }
                if error_content.is_some() {
                  return Err(A::Error::unknown_field("content", FIELDS));
                }
              }
              let _ = channel;
              let event = match (quote_event, raw_content) {
                (Some(ev), None) => ev,
                (None, Some(raw)) => raw.deserialize_into()?,
                (None, None) => return Err(A::Error::missing_field("content")),
                (Some(_), Some(_)) => unreachable!(),
              };
              Ok(WsPublicMessage::QuoteEvent(event))
            }
            "ping" => {
              #[cfg(feature = "strict-serde")]
              {
                const FIELDS: &[&str] = &["type", "time"];
                if sid.is_some() {
                  return Err(A::Error::unknown_field("sid", FIELDS));
                }
                if channel.is_some() {
                  return Err(A::Error::unknown_field("channel", FIELDS));
                }
                if request.is_some() {
                  return Err(A::Error::unknown_field("request", FIELDS));
                }
                if code.is_some() {
                  return Err(A::Error::unknown_field("code", FIELDS));
                }
                if msg.is_some() {
                  return Err(A::Error::unknown_field("msg", FIELDS));
                }
                if quote_event.is_some() || error_content.is_some() || raw_content.is_some() {
                  return Err(A::Error::unknown_field("content", FIELDS));
                }
              }
              let time = time
                .flatten()
                .ok_or_else(|| A::Error::missing_field("time"))?;
              Ok(WsPublicMessage::Ping(WsPing::new(time)))
            }
            "pong" => {
              #[cfg(feature = "strict-serde")]
              {
                const FIELDS: &[&str] = &["type", "time"];
                if sid.is_some() {
                  return Err(A::Error::unknown_field("sid", FIELDS));
                }
                if channel.is_some() {
                  return Err(A::Error::unknown_field("channel", FIELDS));
                }
                if request.is_some() {
                  return Err(A::Error::unknown_field("request", FIELDS));
                }
                if code.is_some() {
                  return Err(A::Error::unknown_field("code", FIELDS));
                }
                if msg.is_some() {
                  return Err(A::Error::unknown_field("msg", FIELDS));
                }
                if quote_event.is_some() || error_content.is_some() || raw_content.is_some() {
                  return Err(A::Error::unknown_field("content", FIELDS));
                }
              }
              let time = time
                .flatten()
                .ok_or_else(|| A::Error::missing_field("time"))?;
              Ok(WsPublicMessage::Pong(WsPong::new(time)))
            }
            "error" => {
              #[cfg(feature = "strict-serde")]
              {
                const FIELDS: &[&str] = &["type", "code", "msg", "channel", "request", "content"];
                if sid.is_some() {
                  return Err(A::Error::unknown_field("sid", FIELDS));
                }
                if time.is_some() {
                  return Err(A::Error::unknown_field("time", FIELDS));
                }
                if quote_event.is_some() {
                  return Err(A::Error::unknown_field("content", FIELDS));
                }
              }
              let content = match (error_content, raw_content) {
                (Some(c), None) => c,
                (None, Some(raw)) => raw.deserialize_into()?,
                (None, None) => None,
                (Some(_), Some(_)) => unreachable!(),
              };
              let mut err = WsError::new();
              if let Some(code) = code.flatten() {
                err = err.with_code(code);
              }
              if let Some(msg) = msg.flatten() {
                err = err.with_msg(msg);
              }
              if let Some(channel) = channel {
                err = err.with_channel(channel);
              }
              if let Some(request) = request.flatten() {
                err = err.with_request(request);
              }
              if let Some(content) = content {
                err = err.with_content(content);
              }
              Ok(WsPublicMessage::Error(Box::new(err)))
            }
            other => Err(A::Error::unknown_variant(other, PUBLIC_MSG_VARIANTS)),
          }
        }
      }

      deserializer.deserialize_map(PublicMessageVisitor)
    }
  }
};
