//! Closed and open protocol enumerations for edgeX V2 REST and WebSocket APIs.

use core::time::Duration;

#[cfg(any(feature = "std", feature = "alloc"))]
use packvec::Utf8Bytes;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::error::{InvalidMarginModeError, ParseEnumError};

/// Order or trade direction (`"BUY"` or `"SELL"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum OrderSide {
  /// Buy / bid side (`"BUY"`).
  #[view(str = "BUY")]
  #[cfg_attr(feature = "serde", serde(rename = "BUY"))]
  Buy,
  /// Sell / ask side (`"SELL"`).
  #[view(str = "SELL")]
  #[cfg_attr(feature = "serde", serde(rename = "SELL"))]
  Sell,
}

impl OrderSide {
  /// Returns the opposite side (`Buy` <-> `Sell`).
  #[inline]
  pub const fn opposite(self) -> Self {
    match self {
      Self::Buy => Self::Sell,
      Self::Sell => Self::Buy,
    }
  }

  /// Returns `true` when buying the synthetic / base asset (matching EIP-712 `isBuyingSynthetic`).
  #[inline]
  pub const fn is_buying_synthetic(self) -> bool {
    matches!(self, Self::Buy)
  }

  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "BUY" => Ok(Self::Buy),
      "SELL" => Ok(Self::Sell),
      _ => Err(ParseEnumError::new("OrderSide")),
    }
  }
}

closed_str_enum_impls!(OrderSide, ParseEnumError);

/// Contract margin mode (`0` = cross margin, `1` = isolated margin).
///
/// `POST /api/v2/private/account/setMarginMode` encodes `marginMode` as `"0"` or `"1"` on the
/// JSON wire and as `uint8` (`0` or `1`) inside EIP-712 `SetMarginPreferenceParams`. Deserialization
/// also accepts integer `0`/`1` and `"CROSS"`/`"ISOLATED"`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
pub enum MarginMode {
  /// Cross margin mode (`"0"` / `0`).
  #[view(str = "0")]
  Cross,
  /// Isolated margin mode (`"1"` / `1`).
  #[view(str = "1")]
  Isolated,
}

impl MarginMode {
  /// Returns the EIP-712 `uint8` wire discriminant (`0` for cross, `1` for isolated).
  #[inline]
  pub const fn as_u8(self) -> u8 {
    match self {
      Self::Cross => 0,
      Self::Isolated => 1,
    }
  }

  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "0" | "CROSS" | "cross" => Ok(Self::Cross),
      "1" | "ISOLATED" | "isolated" => Ok(Self::Isolated),
      _ => Err(ParseEnumError::new("MarginMode")),
    }
  }
}

impl TryFrom<u8> for MarginMode {
  type Error = InvalidMarginModeError;

  #[inline]
  fn try_from(value: u8) -> Result<Self, InvalidMarginModeError> {
    match value {
      0 => Ok(Self::Cross),
      1 => Ok(Self::Isolated),
      other => Err(InvalidMarginModeError::new(other)),
    }
  }
}

impl From<MarginMode> for u8 {
  #[inline]
  fn from(mode: MarginMode) -> Self {
    mode.as_u8()
  }
}

closed_str_enum_impls!(MarginMode, ParseEnumError);

#[cfg(feature = "serde")]
const _: () = {
  use core::fmt;

  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, Visitor},
  };

  impl Serialize for MarginMode {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serializer.serialize_str(self.as_str())
    }
  }

  impl<'de> Deserialize<'de> for MarginMode {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct MarginModeVisitor;

      impl Visitor<'_> for MarginModeVisitor {
        type Value = MarginMode;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter
            .write_str("a margin mode (`\"0\"`, `\"1\"`, `0`, `1`, `\"CROSS\"`, or `\"ISOLATED\"`)")
        }

        fn visit_u64<E: DeError>(self, value: u64) -> Result<Self::Value, E> {
          match value {
            0 => Ok(MarginMode::Cross),
            1 => Ok(MarginMode::Isolated),
            other => Err(E::custom(format_args!("invalid margin mode `{other}`"))),
          }
        }

        fn visit_i64<E: DeError>(self, value: i64) -> Result<Self::Value, E> {
          match value {
            0 => Ok(MarginMode::Cross),
            1 => Ok(MarginMode::Isolated),
            other => Err(E::custom(format_args!("invalid margin mode `{other}`"))),
          }
        }

        fn visit_str<E: DeError>(self, value: &str) -> Result<Self::Value, E> {
          MarginMode::from_str_inner(value)
            .map_err(|_| E::custom(format_args!("invalid margin mode `{value}`")))
        }
      }

      deserializer.deserialize_any(MarginModeVisitor)
    }
  }
};

/// Price source for K-line series and conditional order triggers (`priceType` / `triggerPriceType`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum KlinePriceType {
  /// Unspecified / non-conditional sentinel (`"UNKNOWN_PRICE_TYPE"`).
  #[view(str = "UNKNOWN_PRICE_TYPE")]
  #[cfg_attr(feature = "serde", serde(rename = "UNKNOWN_PRICE_TYPE"))]
  Unknown,
  /// Last executed trade price (`"LAST_PRICE"`).
  #[view(str = "LAST_PRICE")]
  #[cfg_attr(feature = "serde", serde(rename = "LAST_PRICE"))]
  LastPrice,
  /// Decentralized oracle price (`"ORACLE_PRICE"`).
  #[view(str = "ORACLE_PRICE")]
  #[cfg_attr(feature = "serde", serde(rename = "ORACLE_PRICE"))]
  OraclePrice,
  /// Index price (`"INDEX_PRICE"`).
  #[view(str = "INDEX_PRICE")]
  #[cfg_attr(feature = "serde", serde(rename = "INDEX_PRICE"))]
  IndexPrice,
  /// Mark price (`"MARK_PRICE"`).
  #[view(str = "MARK_PRICE")]
  #[cfg_attr(feature = "serde", serde(rename = "MARK_PRICE"))]
  MarkPrice,
  /// Best ask price (`"ASK1_PRICE"`).
  #[view(str = "ASK1_PRICE")]
  #[cfg_attr(feature = "serde", serde(rename = "ASK1_PRICE"))]
  Ask1Price,
  /// Best bid price (`"BID1_PRICE"`).
  #[view(str = "BID1_PRICE")]
  #[cfg_attr(feature = "serde", serde(rename = "BID1_PRICE"))]
  Bid1Price,
  /// Open interest series (`"OPEN_INTEREST"`).
  #[view(str = "OPEN_INTEREST")]
  #[cfg_attr(feature = "serde", serde(rename = "OPEN_INTEREST"))]
  OpenInterest,
}

impl KlinePriceType {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "UNKNOWN_PRICE_TYPE" => Ok(Self::Unknown),
      "LAST_PRICE" => Ok(Self::LastPrice),
      "ORACLE_PRICE" => Ok(Self::OraclePrice),
      "INDEX_PRICE" => Ok(Self::IndexPrice),
      "MARK_PRICE" => Ok(Self::MarkPrice),
      "ASK1_PRICE" => Ok(Self::Ask1Price),
      "BID1_PRICE" => Ok(Self::Bid1Price),
      "OPEN_INTEREST" => Ok(Self::OpenInterest),
      _ => Err(ParseEnumError::new("KlinePriceType")),
    }
  }
}

closed_str_enum_impls!(KlinePriceType, ParseEnumError);

/// Candlestick bar interval (`klineType`) accepted by REST and WebSocket K-line endpoints.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum KlineInterval {
  /// 1-minute bar (`"MINUTE_1"`).
  #[view(str = "MINUTE_1")]
  #[cfg_attr(feature = "serde", serde(rename = "MINUTE_1"))]
  Minute1,
  /// 5-minute bar (`"MINUTE_5"`).
  #[view(str = "MINUTE_5")]
  #[cfg_attr(feature = "serde", serde(rename = "MINUTE_5"))]
  Minute5,
  /// 15-minute bar (`"MINUTE_15"`).
  #[view(str = "MINUTE_15")]
  #[cfg_attr(feature = "serde", serde(rename = "MINUTE_15"))]
  Minute15,
  /// 30-minute bar (`"MINUTE_30"`).
  #[view(str = "MINUTE_30")]
  #[cfg_attr(feature = "serde", serde(rename = "MINUTE_30"))]
  Minute30,
  /// 1-hour bar (`"HOUR_1"`).
  #[view(str = "HOUR_1")]
  #[cfg_attr(feature = "serde", serde(rename = "HOUR_1"))]
  Hour1,
  /// 2-hour bar (`"HOUR_2"`).
  #[view(str = "HOUR_2")]
  #[cfg_attr(feature = "serde", serde(rename = "HOUR_2"))]
  Hour2,
  /// 4-hour bar (`"HOUR_4"`).
  #[view(str = "HOUR_4")]
  #[cfg_attr(feature = "serde", serde(rename = "HOUR_4"))]
  Hour4,
  /// 6-hour bar (`"HOUR_6"`).
  #[view(str = "HOUR_6")]
  #[cfg_attr(feature = "serde", serde(rename = "HOUR_6"))]
  Hour6,
  /// 8-hour bar (`"HOUR_8"`).
  #[view(str = "HOUR_8")]
  #[cfg_attr(feature = "serde", serde(rename = "HOUR_8"))]
  Hour8,
  /// 12-hour bar (`"HOUR_12"`).
  #[view(str = "HOUR_12")]
  #[cfg_attr(feature = "serde", serde(rename = "HOUR_12"))]
  Hour12,
  /// 1-day bar (`"DAY_1"`).
  #[view(str = "DAY_1")]
  #[cfg_attr(feature = "serde", serde(rename = "DAY_1"))]
  Day1,
  /// 1-week bar (`"WEEK_1"`).
  #[view(str = "WEEK_1")]
  #[cfg_attr(feature = "serde", serde(rename = "WEEK_1"))]
  Week1,
  /// 1-month bar (`"MONTH_1"` — nominal 30-day duration).
  #[view(str = "MONTH_1")]
  #[cfg_attr(feature = "serde", serde(rename = "MONTH_1"))]
  Month1,
}

impl KlineInterval {
  /// Returns the nominal [`Duration`] of this candlestick interval.
  #[inline]
  pub const fn as_duration(self) -> Duration {
    let secs = match self {
      Self::Minute1 => 60,
      Self::Minute5 => 5 * 60,
      Self::Minute15 => 15 * 60,
      Self::Minute30 => 30 * 60,
      Self::Hour1 => 60 * 60,
      Self::Hour2 => 2 * 60 * 60,
      Self::Hour4 => 4 * 60 * 60,
      Self::Hour6 => 6 * 60 * 60,
      Self::Hour8 => 8 * 60 * 60,
      Self::Hour12 => 12 * 60 * 60,
      Self::Day1 => 24 * 60 * 60,
      Self::Week1 => 7 * 24 * 60 * 60,
      Self::Month1 => 30 * 24 * 60 * 60,
    };
    Duration::from_secs(secs)
  }

  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "MINUTE_1" => Ok(Self::Minute1),
      "MINUTE_5" => Ok(Self::Minute5),
      "MINUTE_15" => Ok(Self::Minute15),
      "MINUTE_30" => Ok(Self::Minute30),
      "HOUR_1" => Ok(Self::Hour1),
      "HOUR_2" => Ok(Self::Hour2),
      "HOUR_4" => Ok(Self::Hour4),
      "HOUR_6" => Ok(Self::Hour6),
      "HOUR_8" => Ok(Self::Hour8),
      "HOUR_12" => Ok(Self::Hour12),
      "DAY_1" => Ok(Self::Day1),
      "WEEK_1" => Ok(Self::Week1),
      "MONTH_1" => Ok(Self::Month1),
      _ => Err(ParseEnumError::new("KlineInterval")),
    }
  }
}

closed_str_enum_impls!(KlineInterval, ParseEnumError);

/// Supported order book depth levels on edgeX V2 (`15` or `200`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
pub enum DepthLevel {
  /// Top 15 bid/ask levels (`15`).
  #[view(str = "15")]
  L15,
  /// Top 200 bid/ask levels (`200`).
  #[view(str = "200")]
  L200,
}

impl DepthLevel {
  /// Returns the numeric depth level (`15` or `200`).
  #[inline]
  pub const fn as_u32(self) -> u32 {
    match self {
      Self::L15 => 15,
      Self::L200 => 200,
    }
  }

  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "15" => Ok(Self::L15),
      "200" => Ok(Self::L200),
      _ => Err(ParseEnumError::new("DepthLevel")),
    }
  }
}

closed_str_enum_impls!(DepthLevel, ParseEnumError);

#[cfg(feature = "serde")]
const _: () = {
  use core::fmt;

  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, Visitor},
  };

  impl Serialize for DepthLevel {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serializer.serialize_u32(self.as_u32())
    }
  }

  impl<'de> Deserialize<'de> for DepthLevel {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct DepthLevelVisitor;

      impl Visitor<'_> for DepthLevelVisitor {
        type Value = DepthLevel;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a depth level of 15 or 200")
        }

        fn visit_u64<E: DeError>(self, value: u64) -> Result<Self::Value, E> {
          match value {
            15 => Ok(DepthLevel::L15),
            200 => Ok(DepthLevel::L200),
            other => Err(E::custom(format_args!("unsupported depth level `{other}`"))),
          }
        }

        fn visit_i64<E: DeError>(self, value: i64) -> Result<Self::Value, E> {
          match value {
            15 => Ok(DepthLevel::L15),
            200 => Ok(DepthLevel::L200),
            other => Err(E::custom(format_args!("unsupported depth level `{other}`"))),
          }
        }

        fn visit_str<E: DeError>(self, value: &str) -> Result<Self::Value, E> {
          DepthLevel::from_str_inner(value)
            .map_err(|_| E::custom(format_args!("unsupported depth level `{value}`")))
        }
      }

      deserializer.deserialize_any(DepthLevelVisitor)
    }
  }
};

/// Order book update kind (`depthType` inside `OrderBook`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum DepthType {
  /// Unspecified sentinel (`"UNKNOWN_DEPTH_TYPE"`).
  #[view(str = "UNKNOWN_DEPTH_TYPE")]
  #[cfg_attr(feature = "serde", serde(rename = "UNKNOWN_DEPTH_TYPE"))]
  Unknown,
  /// Full depth snapshot (`"SNAPSHOT"`).
  #[view(str = "SNAPSHOT")]
  #[cfg_attr(feature = "serde", serde(rename = "SNAPSHOT"))]
  Snapshot,
  /// Incremental depth diff (`"CHANGED"`).
  #[view(str = "CHANGED")]
  #[cfg_attr(feature = "serde", serde(rename = "CHANGED"))]
  Changed,
}

impl DepthType {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "UNKNOWN_DEPTH_TYPE" => Ok(Self::Unknown),
      "SNAPSHOT" => Ok(Self::Snapshot),
      "CHANGED" => Ok(Self::Changed),
      _ => Err(ParseEnumError::new("DepthType")),
    }
  }
}

closed_str_enum_impls!(DepthType, ParseEnumError);

/// Liquidity role of an order fill (`"MAKER"` or `"TAKER"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum FillDirection {
  /// Resting maker fill (`"MAKER"`).
  #[view(str = "MAKER")]
  #[cfg_attr(feature = "serde", serde(rename = "MAKER"))]
  Maker,
  /// Aggressive taker fill (`"TAKER"`).
  #[view(str = "TAKER")]
  #[cfg_attr(feature = "serde", serde(rename = "TAKER"))]
  Taker,
}

impl FillDirection {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "MAKER" => Ok(Self::Maker),
      "TAKER" => Ok(Self::Taker),
      _ => Err(ParseEnumError::new("FillDirection")),
    }
  }
}

closed_str_enum_impls!(FillDirection, ParseEnumError);

/// Public WebSocket `quote-event.content.dataType` stage (`Snapshot` or `Changed`).
///
/// Live mainnet pushes emit `"Snapshot"` for initial snapshots and lowercase `"changed"` for
/// incremental updates (whereas documentation examples show `"Changed"`). Both casings are
/// accepted on deserialization.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum WsDataType {
  /// Initial channel snapshot (`"Snapshot"` / `"snapshot"`).
  #[view(str = "Snapshot")]
  #[cfg_attr(feature = "serde", serde(rename = "Snapshot", alias = "snapshot"))]
  Snapshot,
  /// Incremental channel update (`"Changed"` / `"changed"`).
  #[view(str = "Changed")]
  #[cfg_attr(feature = "serde", serde(rename = "Changed", alias = "changed"))]
  Changed,
}

impl WsDataType {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "Snapshot" | "snapshot" => Ok(Self::Snapshot),
      "Changed" | "changed" => Ok(Self::Changed),
      _ => Err(ParseEnumError::new("WsDataType")),
    }
  }
}

closed_str_enum_impls!(WsDataType, ParseEnumError);

/// Top-level edgeX V2 REST response code (`"SUCCESS"` or venue error code string).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum ResponseCode {
  /// Request succeeded (`"SUCCESS"`).
  Success,
  /// Invalid request parameter (`"INVALID_PARAMETER"`).
  InvalidParameter,
  /// Gateway rejected a parameter value (`"GATEWAY_PARAM_INVALID"`).
  GatewayParamInvalid,
  /// Gateway rejected a request missing a required header (`"GATEWAY_HEADER_REQUIRED"`).
  GatewayHeaderRequired,
  /// Target account does not exist (`"ACCOUNT_NOT_FOUND"`).
  AccountNotFound,
  /// Account balance or margin is insufficient (`"INSUFFICIENT_BALANCE"`).
  InsufficientBalance,
  /// Target order was not found (`"ORDER_NOT_FOUND"`).
  OrderNotFound,
  /// Transport HMAC or EIP-712 L2 signature verification failed (`"SIGNATURE_ERROR"`).
  SignatureError,
  /// Request rate limit exceeded (`"RATE_LIMIT_EXCEEDED"`).
  RateLimitExceeded,
  /// Unrecognized wire code (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl ResponseCode {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Success => "SUCCESS",
      Self::InvalidParameter => "INVALID_PARAMETER",
      Self::GatewayParamInvalid => "GATEWAY_PARAM_INVALID",
      Self::GatewayHeaderRequired => "GATEWAY_HEADER_REQUIRED",
      Self::AccountNotFound => "ACCOUNT_NOT_FOUND",
      Self::InsufficientBalance => "INSUFFICIENT_BALANCE",
      Self::OrderNotFound => "ORDER_NOT_FOUND",
      Self::SignatureError => "SIGNATURE_ERROR",
      Self::RateLimitExceeded => "RATE_LIMIT_EXCEEDED",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "SUCCESS" => Some(Self::Success),
      "INVALID_PARAMETER" => Some(Self::InvalidParameter),
      "GATEWAY_PARAM_INVALID" => Some(Self::GatewayParamInvalid),
      "GATEWAY_HEADER_REQUIRED" => Some(Self::GatewayHeaderRequired),
      "ACCOUNT_NOT_FOUND" => Some(Self::AccountNotFound),
      "INSUFFICIENT_BALANCE" => Some(Self::InsufficientBalance),
      "ORDER_NOT_FOUND" => Some(Self::OrderNotFound),
      "SIGNATURE_ERROR" => Some(Self::SignatureError),
      "RATE_LIMIT_EXCEEDED" => Some(Self::RateLimitExceeded),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(ResponseCode, "an edgeX response code string");

/// Order execution type (`LIMIT`, `MARKET`, `STOP_LIMIT`, `STOP_MARKET`, `TAKE_PROFIT_LIMIT`,
/// `TAKE_PROFIT_MARKET`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum OrderType {
  /// Unspecified sentinel (`"UNKNOWN_ORDER_TYPE"`).
  Unknown,
  /// Limit order (`"LIMIT"`).
  Limit,
  /// Market order (`"MARKET"`).
  Market,
  /// Stop-limit conditional order (`"STOP_LIMIT"`).
  StopLimit,
  /// Stop-market conditional order (`"STOP_MARKET"`).
  StopMarket,
  /// Take-profit limit conditional order (`"TAKE_PROFIT_LIMIT"`).
  TakeProfitLimit,
  /// Take-profit market conditional order (`"TAKE_PROFIT_MARKET"`).
  TakeProfitMarket,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl OrderType {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Unknown => "UNKNOWN_ORDER_TYPE",
      Self::Limit => "LIMIT",
      Self::Market => "MARKET",
      Self::StopLimit => "STOP_LIMIT",
      Self::StopMarket => "STOP_MARKET",
      Self::TakeProfitLimit => "TAKE_PROFIT_LIMIT",
      Self::TakeProfitMarket => "TAKE_PROFIT_MARKET",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "UNKNOWN_ORDER_TYPE" => Some(Self::Unknown),
      "LIMIT" => Some(Self::Limit),
      "MARKET" => Some(Self::Market),
      "STOP_LIMIT" => Some(Self::StopLimit),
      "STOP_MARKET" => Some(Self::StopMarket),
      "TAKE_PROFIT_LIMIT" => Some(Self::TakeProfitLimit),
      "TAKE_PROFIT_MARKET" => Some(Self::TakeProfitMarket),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(OrderType, "an order type string");

/// Order time-in-force policy.
///
/// `createOrder` and order queries use long names (`"GOOD_TIL_CANCEL"`, `"IMMEDIATE_OR_CANCEL"`,
/// `"FILL_OR_KILL"`, `"POST_ONLY"`), while `getPositionOrders` emits short forms (`"GTC"`, `"IOC"`,
/// `"FOK"`). Deserialization accepts both forms and serializes the canonical long form.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum TimeInForce {
  /// Unspecified sentinel (`"UNKNOWN_TIME_IN_FORCE"`).
  Unknown,
  /// Good-til-cancel (`"GOOD_TIL_CANCEL"` or `"GTC"`).
  GoodTilCancel,
  /// Immediate-or-cancel (`"IMMEDIATE_OR_CANCEL"` or `"IOC"`).
  ImmediateOrCancel,
  /// Fill-or-kill (`"FILL_OR_KILL"` or `"FOK"`).
  FillOrKill,
  /// Maker-only post-only (`"POST_ONLY"`).
  PostOnly,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl TimeInForce {
  /// Returns the canonical V2 wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Unknown => "UNKNOWN_TIME_IN_FORCE",
      Self::GoodTilCancel => "GOOD_TIL_CANCEL",
      Self::ImmediateOrCancel => "IMMEDIATE_OR_CANCEL",
      Self::FillOrKill => "FILL_OR_KILL",
      Self::PostOnly => "POST_ONLY",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "UNKNOWN_TIME_IN_FORCE" => Some(Self::Unknown),
      "GOOD_TIL_CANCEL" | "GTC" => Some(Self::GoodTilCancel),
      "IMMEDIATE_OR_CANCEL" | "IOC" => Some(Self::ImmediateOrCancel),
      "FILL_OR_KILL" | "FOK" => Some(Self::FillOrKill),
      "POST_ONLY" => Some(Self::PostOnly),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(TimeInForce, "a time-in-force string");

/// Order lifecycle status.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum OrderStatus {
  /// Unspecified sentinel (`"UNKNOWN_ORDER_STATUS"`).
  Unknown,
  /// Order accepted and pending admission (`"PENDING"`).
  Pending,
  /// Active resting order (`"OPEN"`).
  Open,
  /// Completely filled (`"FILLED"`).
  Filled,
  /// Cancellation in progress (`"CANCELING"`).
  Canceling,
  /// Canceled (`"CANCELED"`).
  Canceled,
  /// Conditional / TP / SL order waiting for its trigger (`"UNTRIGGERED"`).
  Untriggered,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl OrderStatus {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Unknown => "UNKNOWN_ORDER_STATUS",
      Self::Pending => "PENDING",
      Self::Open => "OPEN",
      Self::Filled => "FILLED",
      Self::Canceling => "CANCELING",
      Self::Canceled => "CANCELED",
      Self::Untriggered => "UNTRIGGERED",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "UNKNOWN_ORDER_STATUS" => Some(Self::Unknown),
      "PENDING" => Some(Self::Pending),
      "OPEN" => Some(Self::Open),
      "FILLED" => Some(Self::Filled),
      "CANCELING" => Some(Self::Canceling),
      "CANCELED" => Some(Self::Canceled),
      "UNTRIGGERED" => Some(Self::Untriggered),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(OrderStatus, "an order status string");

/// Account lifecycle status (`AccountInfo.status`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum AccountStatus {
  /// Unspecified sentinel (`"UNKNOWN_ACCOUNT_STATUS"`).
  Unknown,
  /// Pending onboarding / censoring (`"CENSORING"`).
  Censoring,
  /// Active normal trading account (`"NORMAL"`).
  Normal,
  /// Disabled account (`"DISABLED"`).
  Disabled,
  /// Invalid account (`"INVALID"`).
  Invalid,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl AccountStatus {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Unknown => "UNKNOWN_ACCOUNT_STATUS",
      Self::Censoring => "CENSORING",
      Self::Normal => "NORMAL",
      Self::Disabled => "DISABLED",
      Self::Invalid => "INVALID",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "UNKNOWN_ACCOUNT_STATUS" => Some(Self::Unknown),
      "CENSORING" => Some(Self::Censoring),
      "NORMAL" => Some(Self::Normal),
      "DISABLED" => Some(Self::Disabled),
      "INVALID" => Some(Self::Invalid),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(AccountStatus, "an account status string");

/// Collateral transaction category (`CollateralTransaction.tx_type`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum CollateralTransactionType {
  /// Unspecified sentinel (`"UNKNOWN_COLLATERAL_TRANSACTION_TYPE"`).
  Unknown,
  /// On-chain or bridge deposit (`"DEPOSIT"`).
  Deposit,
  /// Withdrawal (`"WITHDRAW"`).
  Withdraw,
  /// Internal transfer in (`"TRANSFER_IN"`).
  TransferIn,
  /// Internal transfer out (`"TRANSFER_OUT"`).
  TransferOut,
  /// Position buy settlement (`"POSITION_BUY"`).
  PositionBuy,
  /// Position sell settlement (`"POSITION_SELL"`).
  PositionSell,
  /// Periodic funding fee settlement (`"POSITION_FUNDING"`).
  PositionFunding,
  /// Trading fee income (`"FILL_FEE_INCOME"`).
  FillFeeIncome,
  /// Administrative adjustment (`"BUG_FIX_COLLATERAL_TRANSACTION_TYPE"`).
  BugFix,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl CollateralTransactionType {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Unknown => "UNKNOWN_COLLATERAL_TRANSACTION_TYPE",
      Self::Deposit => "DEPOSIT",
      Self::Withdraw => "WITHDRAW",
      Self::TransferIn => "TRANSFER_IN",
      Self::TransferOut => "TRANSFER_OUT",
      Self::PositionBuy => "POSITION_BUY",
      Self::PositionSell => "POSITION_SELL",
      Self::PositionFunding => "POSITION_FUNDING",
      Self::FillFeeIncome => "FILL_FEE_INCOME",
      Self::BugFix => "BUG_FIX_COLLATERAL_TRANSACTION_TYPE",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "UNKNOWN_COLLATERAL_TRANSACTION_TYPE" => Some(Self::Unknown),
      "DEPOSIT" => Some(Self::Deposit),
      "WITHDRAW" => Some(Self::Withdraw),
      "TRANSFER_IN" => Some(Self::TransferIn),
      "TRANSFER_OUT" => Some(Self::TransferOut),
      "POSITION_BUY" => Some(Self::PositionBuy),
      "POSITION_SELL" => Some(Self::PositionSell),
      "POSITION_FUNDING" => Some(Self::PositionFunding),
      "FILL_FEE_INCOME" => Some(Self::FillFeeIncome),
      "BUG_FIX_COLLATERAL_TRANSACTION_TYPE" => Some(Self::BugFix),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(
  CollateralTransactionType,
  "a collateral transaction type string"
);

/// Position ledger movement type (`PositionTransaction.tx_type`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum PositionTransactionType {
  /// Unspecified sentinel (`"UNKNOWN_POSITION_TRANSACTION_TYPE"`).
  Unknown,
  /// Position increased / closed by buy fill (`"BUY_POSITION"`).
  BuyPosition,
  /// Position increased / closed by sell fill (`"SELL_POSITION"`).
  SellPosition,
  /// Funding settlement (`"FUNDING_SETTLEMENT"`).
  FundingSettlement,
  /// Liquidation execution (`"LIQUIDATE"`).
  Liquidate,
  /// Auto-deleveraging execution (`"DELEVERAGE"`).
  Deleverage,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl PositionTransactionType {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Unknown => "UNKNOWN_POSITION_TRANSACTION_TYPE",
      Self::BuyPosition => "BUY_POSITION",
      Self::SellPosition => "SELL_POSITION",
      Self::FundingSettlement => "FUNDING_SETTLEMENT",
      Self::Liquidate => "LIQUIDATE",
      Self::Deleverage => "DELEVERAGE",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "UNKNOWN_POSITION_TRANSACTION_TYPE" => Some(Self::Unknown),
      "BUY_POSITION" => Some(Self::BuyPosition),
      "SELL_POSITION" => Some(Self::SellPosition),
      "FUNDING_SETTLEMENT" => Some(Self::FundingSettlement),
      "LIQUIDATE" => Some(Self::Liquidate),
      "DELEVERAGE" => Some(Self::Deleverage),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(
  PositionTransactionType,
  "a position transaction type string"
);

/// Transaction censoring and L2 batch confirmation status (`censorStatus`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum CensorStatus {
  /// Unspecified sentinel (`"UNKNOWN_TRANSACTION_STATUS"`).
  Unknown,
  /// Initialized (`"INIT"`).
  Init,
  /// Accepted by sequencer censor (`"CENSOR_SUCCESS"`).
  CensorSuccess,
  /// Rejected by sequencer censor (`"CENSOR_FAILURE"`).
  CensorFailure,
  /// Confirmed on L2 (`"L2_APPROVED"`).
  L2Approved,
  /// Rejected on L2 (`"L2_REJECT"`).
  L2Reject,
  /// L2 rejection finalized (`"L2_REJECT_APPROVED"`).
  L2RejectApproved,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl CensorStatus {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Unknown => "UNKNOWN_TRANSACTION_STATUS",
      Self::Init => "INIT",
      Self::CensorSuccess => "CENSOR_SUCCESS",
      Self::CensorFailure => "CENSOR_FAILURE",
      Self::L2Approved => "L2_APPROVED",
      Self::L2Reject => "L2_REJECT",
      Self::L2RejectApproved => "L2_REJECT_APPROVED",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "UNKNOWN_TRANSACTION_STATUS" => Some(Self::Unknown),
      "INIT" => Some(Self::Init),
      "CENSOR_SUCCESS" => Some(Self::CensorSuccess),
      "CENSOR_FAILURE" => Some(Self::CensorFailure),
      "L2_APPROVED" => Some(Self::L2Approved),
      "L2_REJECT" => Some(Self::L2Reject),
      "L2_REJECT_APPROVED" => Some(Self::L2RejectApproved),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(CensorStatus, "a censor status string");

/// Internal transfer reason category (`transferReason`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum TransferReason {
  /// Unspecified sentinel (`"UNKNOWN_TRANSFER_REASON"`).
  Unknown,
  /// User-initiated inter-account transfer (`"USER_TRANSFER"`).
  UserTransfer,
  /// Fast withdrawal transfer (`"FAST_WITHDRAW"`).
  FastWithdraw,
  /// Cross-chain deposit transfer (`"CROSS_DEPOSIT"`).
  CrossDeposit,
  /// Cross-chain withdrawal transfer (`"CROSS_WITHDRAW"`).
  CrossWithdraw,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl TransferReason {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Unknown => "UNKNOWN_TRANSFER_REASON",
      Self::UserTransfer => "USER_TRANSFER",
      Self::FastWithdraw => "FAST_WITHDRAW",
      Self::CrossDeposit => "CROSS_DEPOSIT",
      Self::CrossWithdraw => "CROSS_WITHDRAW",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "UNKNOWN_TRANSFER_REASON" => Some(Self::Unknown),
      "USER_TRANSFER" => Some(Self::UserTransfer),
      "FAST_WITHDRAW" => Some(Self::FastWithdraw),
      "CROSS_DEPOSIT" => Some(Self::CrossDeposit),
      "CROSS_WITHDRAW" => Some(Self::CrossWithdraw),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(TransferReason, "a transfer reason string");

/// Lifecycle status of an internal transfer (`TransferIn` / `TransferOut`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum TransferStatus {
  /// Unspecified sentinel (`"UNKNOWN_TRANSFER_STATUS"`).
  Unknown,
  /// Pending validation checks (`"PENDING_CHECKING"`).
  PendingChecking,
  /// Pending censor execution (`"PENDING_CENSORING"`).
  PendingCensoring,
  /// Accepted by censor (`"SUCCESS_CENSOR_SUCCESS"`).
  SuccessCensorSuccess,
  /// Confirmed on L2 (`"SUCCESS_L2_APPROVED"`).
  SuccessL2Approved,
  /// Failed validation (`"FAILED_CHECK_INVALID"`).
  FailedCheckInvalid,
  /// Rejected by censor (`"FAILED_CENSOR_FAILURE"`).
  FailedCensorFailure,
  /// Rejected on L2 (`"FAILED_L2_REJECT"`).
  FailedL2Reject,
  /// L2 rejection finalized (`"FAILED_L2_REJECT_APPROVED"`).
  FailedL2RejectApproved,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl TransferStatus {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Unknown => "UNKNOWN_TRANSFER_STATUS",
      Self::PendingChecking => "PENDING_CHECKING",
      Self::PendingCensoring => "PENDING_CENSORING",
      Self::SuccessCensorSuccess => "SUCCESS_CENSOR_SUCCESS",
      Self::SuccessL2Approved => "SUCCESS_L2_APPROVED",
      Self::FailedCheckInvalid => "FAILED_CHECK_INVALID",
      Self::FailedCensorFailure => "FAILED_CENSOR_FAILURE",
      Self::FailedL2Reject => "FAILED_L2_REJECT",
      Self::FailedL2RejectApproved => "FAILED_L2_REJECT_APPROVED",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "UNKNOWN_TRANSFER_STATUS" => Some(Self::Unknown),
      "PENDING_CHECKING" => Some(Self::PendingChecking),
      "PENDING_CENSORING" => Some(Self::PendingCensoring),
      "SUCCESS_CENSOR_SUCCESS" => Some(Self::SuccessCensorSuccess),
      "SUCCESS_L2_APPROVED" => Some(Self::SuccessL2Approved),
      "FAILED_CHECK_INVALID" => Some(Self::FailedCheckInvalid),
      "FAILED_CENSOR_FAILURE" => Some(Self::FailedCensorFailure),
      "FAILED_L2_REJECT" => Some(Self::FailedL2Reject),
      "FAILED_L2_REJECT_APPROVED" => Some(Self::FailedL2RejectApproved),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(TransferStatus, "a transfer status string");

/// Private WebSocket `trade-event.content.event` business event kind.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum WsTradeEventKind {
  /// Full initial account snapshot (`"Snapshot"`).
  Snapshot,
  /// Order lifecycle / fill / position update (`"ORDER_UPDATE"`).
  OrderUpdate,
  /// Deposit status update (`"DEPOSIT_UPDATE"`).
  DepositUpdate,
  /// Withdrawal status update (`"WITHDRAW_UPDATE"`).
  WithdrawUpdate,
  /// Internal transfer-in update (`"TRANSFER_IN_UPDATE"`).
  TransferInUpdate,
  /// Internal transfer-out update (`"TRANSFER_OUT_UPDATE"`).
  TransferOutUpdate,
  /// Periodic funding fee settlement (`"FUNDING_SETTLEMENT"`).
  FundingSettlement,
  /// Unrecognized wire event kind (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl WsTradeEventKind {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Snapshot => "Snapshot",
      Self::OrderUpdate => "ORDER_UPDATE",
      Self::DepositUpdate => "DEPOSIT_UPDATE",
      Self::WithdrawUpdate => "WITHDRAW_UPDATE",
      Self::TransferInUpdate => "TRANSFER_IN_UPDATE",
      Self::TransferOutUpdate => "TRANSFER_OUT_UPDATE",
      Self::FundingSettlement => "FUNDING_SETTLEMENT",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "Snapshot" => Some(Self::Snapshot),
      "ORDER_UPDATE" => Some(Self::OrderUpdate),
      "DEPOSIT_UPDATE" => Some(Self::DepositUpdate),
      "WITHDRAW_UPDATE" => Some(Self::WithdrawUpdate),
      "TRANSFER_IN_UPDATE" => Some(Self::TransferInUpdate),
      "TRANSFER_OUT_UPDATE" => Some(Self::TransferOutUpdate),
      "FUNDING_SETTLEMENT" => Some(Self::FundingSettlement),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(WsTradeEventKind, "a private WebSocket trade event kind");

/// Market liquidity regime emitted on WebSocket `ticker` updates for select FX and stock contracts
/// (`"HIGH"`, `"MEDIUM"`, or `"LOW"`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum LiquidityLevel {
  /// High / normal underlying market liquidity (`"HIGH"`).
  High,
  /// Reduced / holiday underlying market liquidity (`"MEDIUM"`).
  Medium,
  /// Low / off-hours underlying market liquidity (`"LOW"`).
  Low,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl LiquidityLevel {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::High => "HIGH",
      Self::Medium => "MEDIUM",
      Self::Low => "LOW",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "HIGH" => Some(Self::High),
      "MEDIUM" => Some(Self::Medium),
      "LOW" => Some(Self::Low),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(LiquidityLevel, "a ticker liquidity level string");
