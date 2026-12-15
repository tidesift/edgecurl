//! Strongly-typed edgeX V2 identifiers, nonces, addresses, and unit-explicit timestamps.

use core::{fmt, str::FromStr};

use vitrina::View;

#[cfg(any(feature = "std", feature = "alloc"))]
use crate::error::{InvalidEvmAddressError, InvalidHexDataError};

string_u64_id_newtype!(
  /// Generic stringified unsigned 64-bit wire identifier (`"30000001"`).
  StringId
);

string_u64_id_newtype!(
  /// Perpetual contract identifier (for example, `"30000001"` for `BTCUSDC`).
  ContractId
);

string_u64_id_newtype!(
  /// Collateral or asset coin identifier (for example, `"1000"` for `USDC`).
  CoinId
);

string_u64_id_newtype!(
  /// edgeX trading account identifier (`u64`, encoded as a decimal string on REST).
  AccountId
);

string_u64_id_newtype!(
  /// edgeX user identifier (`u64`, encoded as a decimal string on REST).
  UserId
);

string_u64_id_newtype!(
  /// Exchange-assigned snowflake order identifier (`u64`, encoded as a decimal string on REST).
  OrderId
);

string_u64_id_newtype!(
  /// Exchange-assigned candlestick bar identifier (`u64`, encoded as a decimal string on REST).
  KlineId
);

string_u64_id_newtype!(
  /// Exchange-assigned collateral, position, or order-fill transaction identifier (`u64`).
  TransactionId
);

string_u64_id_newtype!(
  /// Exchange-assigned internal transfer, deposit, or withdrawal record identifier (`u64`).
  TransferId
);

string_u64_id_newtype!(
  /// L2 EIP-712 signature nonce (`l2Nonce`, derived from `SHA-256(clientOrderId)`).
  Nonce
);

/// Unix epoch timestamp in **milliseconds** (`i64`).
///
/// edgeX V2 REST endpoints and WebSocket heartbeat frames encode millisecond timestamps as quoted
/// JSON strings (for example, `"1797009877711"`), whereas Private WebSocket `trade-event.content.time`
/// encodes them as JSON integers. This type serializes canonically as a quoted decimal string and
/// accepts both quoted strings and JSON integers on deserialization; integer-encoded fields use the
/// internal `ts_ms_as_int` serde codec.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct TimestampMs(i64);

/// Alias matching the design specification's quoted-millisecond timestamp naming.
pub type TimestampMsStr = TimestampMs;

impl TimestampMs {
  /// Sentinel zero timestamp (`0`).
  pub const ZERO: Self = Self(0);

  /// Creates a [`TimestampMs`] from raw Unix milliseconds.
  #[inline]
  pub const fn new(millis: i64) -> Self {
    Self(millis)
  }

  /// Returns the raw Unix milliseconds value.
  #[inline]
  pub const fn as_millis(self) -> i64 {
    self.0
  }

  /// Converts to whole Unix seconds, truncating toward zero.
  #[inline]
  pub const fn as_secs_trunc(self) -> TimestampSec {
    TimestampSec::new(self.0 / 1_000)
  }

  /// Returns `true` if this timestamp equals `0`.
  #[inline]
  pub const fn is_zero(self) -> bool {
    self.0 == 0
  }
}

impl From<i64> for TimestampMs {
  #[inline]
  fn from(millis: i64) -> Self {
    Self(millis)
  }
}

impl From<TimestampMs> for i64 {
  #[inline]
  fn from(ts: TimestampMs) -> Self {
    ts.0
  }
}

impl fmt::Display for TimestampMs {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

impl FromStr for TimestampMs {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, core::num::ParseIntError> {
    s.parse::<i64>().map(Self)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error as DeError, Visitor},
  };

  impl Serialize for TimestampMs {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serializer.collect_str(&self.0)
    }
  }

  impl<'de> Deserialize<'de> for TimestampMs {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct TimestampMsVisitor;

      impl Visitor<'_> for TimestampMsVisitor {
        type Value = TimestampMs;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a Unix millisecond timestamp string or integer")
        }

        fn visit_i64<E: DeError>(self, value: i64) -> Result<Self::Value, E> {
          Ok(TimestampMs(value))
        }

        fn visit_u64<E: DeError>(self, value: u64) -> Result<Self::Value, E> {
          i64::try_from(value)
            .map(TimestampMs)
            .map_err(|_| E::custom(format_args!("millisecond timestamp out of range: {value}")))
        }

        fn visit_str<E: DeError>(self, value: &str) -> Result<Self::Value, E> {
          value.parse::<i64>().map(TimestampMs).map_err(|_| {
            E::custom(format_args!(
              "invalid millisecond timestamp string `{value}`"
            ))
          })
        }
      }

      deserializer.deserialize_any(TimestampMsVisitor)
    }
  }
};

/// Unix epoch timestamp in **seconds** (`i64`).
///
/// Used on unified-asset withdrawal `attempt.expireTime` and EIP-712 `OrderBase.expirationTimestamp`.
/// Serializes canonically as a JSON integer and accepts both integers and decimal strings on
/// deserialization.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct TimestampSec(i64);

impl TimestampSec {
  /// Sentinel zero timestamp (`0`).
  pub const ZERO: Self = Self(0);

  /// Creates a [`TimestampSec`] from raw Unix seconds.
  #[inline]
  pub const fn new(secs: i64) -> Self {
    Self(secs)
  }

  /// Returns the raw Unix seconds value.
  #[inline]
  pub const fn as_secs(self) -> i64 {
    self.0
  }

  /// Converts to [`TimestampMs`], returning `None` on signed 64-bit overflow.
  #[inline]
  pub const fn to_millis(self) -> Option<TimestampMs> {
    match self.0.checked_mul(1_000) {
      Some(ms) => Some(TimestampMs::new(ms)),
      None => None,
    }
  }

  /// Returns `true` if this timestamp equals `0`.
  #[inline]
  pub const fn is_zero(self) -> bool {
    self.0 == 0
  }
}

impl From<i64> for TimestampSec {
  #[inline]
  fn from(secs: i64) -> Self {
    Self(secs)
  }
}

impl From<TimestampSec> for i64 {
  #[inline]
  fn from(ts: TimestampSec) -> Self {
    ts.0
  }
}

impl fmt::Display for TimestampSec {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

impl FromStr for TimestampSec {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, core::num::ParseIntError> {
    s.parse::<i64>().map(Self)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error as DeError, Visitor},
  };

  impl Serialize for TimestampSec {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serializer.serialize_i64(self.0)
    }
  }

  impl<'de> Deserialize<'de> for TimestampSec {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct TimestampSecVisitor;

      impl Visitor<'_> for TimestampSecVisitor {
        type Value = TimestampSec;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a Unix second timestamp integer or string")
        }

        fn visit_i64<E: DeError>(self, value: i64) -> Result<Self::Value, E> {
          Ok(TimestampSec(value))
        }

        fn visit_u64<E: DeError>(self, value: u64) -> Result<Self::Value, E> {
          i64::try_from(value)
            .map(TimestampSec)
            .map_err(|_| E::custom(format_args!("second timestamp out of range: {value}")))
        }

        fn visit_str<E: DeError>(self, value: &str) -> Result<Self::Value, E> {
          value
            .parse::<i64>()
            .map(TimestampSec)
            .map_err(|_| E::custom(format_args!("invalid second timestamp string `{value}`")))
        }
      }

      deserializer.deserialize_any(TimestampSecVisitor)
    }
  }
};

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Client-assigned idempotency order identifier (`clientOrderId`).
  ClientOrderId
);

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Client-assigned idempotency transfer or withdrawal identifier (`clientTransferId` / `clientWithdrawId`).
  ClientTransferId
);

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Perpetual contract display symbol (for example, `BTCUSDC`).
  ContractName
);

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Coin or token symbol name (for example, `USDC`, `BTC`).
  CoinName
);

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Server-assigned WebSocket session identifier (`connected.sid`).
  SessionId
);

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Public trade fill ticket identifier emitted on WebSocket `trades.{contractId}` (`ticketId`).
  TicketId
);

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Opaque cursor offset token returned in `nextPageOffsetData` and passed back as `offsetData`.
  PageOffset
);

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// `0x`-prefixed 20-byte EVM address (EDGE Chain verifying contract, vault, token, or signer).
  EvmAddress
);

#[cfg(any(feature = "std", feature = "alloc"))]
impl EvmAddress {
  /// The zero EVM address (`0x0000000000000000000000000000000000000000`).
  pub const ZERO_STR: &str = "0x0000000000000000000000000000000000000000";

  /// Native EVM gas token sentinel used by the edgeX Unified Asset API.
  pub const NATIVE_TOKEN_STR: &str = "0xEeeeeEeeeEeEeeEeEeEeeEEEeeeeEeeeeeeeEEeE";

  /// Validates and constructs an [`EvmAddress`] (`0x` followed by exactly 40 ASCII hex digits).
  #[inline]
  pub fn try_new(value: impl Into<Self>) -> Result<Self, InvalidEvmAddressError> {
    let addr = value.into();
    if addr.is_valid() {
      Ok(addr)
    } else {
      Err(InvalidEvmAddressError::new())
    }
  }

  /// Returns `true` if `s` has a `0x` prefix followed by exactly 40 ASCII hexadecimal digits.
  #[inline]
  pub fn is_valid_str(s: &str) -> bool {
    let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) else {
      return false;
    };
    hex.len() == 40 && hex.bytes().all(|b| b.is_ascii_hexdigit())
  }

  /// Returns `true` if the stored string is a valid 20-byte `0x`-prefixed EVM address.
  #[inline]
  pub fn is_valid(&self) -> bool {
    Self::is_valid_str(self.as_str())
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Hexadecimal byte string (typically `0x`-prefixed, such as EIP-712 `l2Signature`,
  /// `syntheticAssetId`, `assetId`, permission masks, or calldata).
  HexData
);

#[cfg(any(feature = "std", feature = "alloc"))]
impl HexData {
  /// Validates and constructs a [`HexData`] (`0x` followed by 1 or more ASCII hex digits, or
  /// non-empty raw hex digits such as legacy unprefixed 128-char signatures).
  #[inline]
  pub fn try_new(value: impl Into<Self>) -> Result<Self, InvalidHexDataError> {
    let hex = value.into();
    if hex.is_valid() {
      Ok(hex)
    } else {
      Err(InvalidHexDataError::new())
    }
  }

  /// Returns `true` if `s` is non-empty ASCII hexadecimal (with optional `0x`/`0X` prefix).
  #[inline]
  pub fn is_valid_str(s: &str) -> bool {
    let hex = s
      .strip_prefix("0x")
      .or_else(|| s.strip_prefix("0X"))
      .unwrap_or(s);
    !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit())
  }

  /// Returns `true` if the stored string is valid hexadecimal data.
  #[inline]
  pub fn is_valid(&self) -> bool {
    Self::is_valid_str(self.as_str())
  }
}
