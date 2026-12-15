//! Exact base-10 decimal seam and hexadecimal integer codecs for edgeX V2 wire values.

use core::{
  fmt,
  ops::{Add, Neg, Sub},
  str::FromStr,
};

use packvec::Utf8Bytes;
use vitrina::View;

pub use crate::error::ParseDecimalError;
use crate::error::ParseHexIntError;

/// Exact base-10 decimal number serialized strictly as a JSON string on the wire.
///
/// edgeX V2 encodes prices, sizes, funding rates, fees, balances, and open interest values as
/// base-10 decimal strings (up to 23 significant digits and 18 fractional digits observed on live
/// mainnet). This transparent wrapper hides the underlying backend so the crate can swap decimal
/// implementations without changing the public API while preserving trailing fractional zeros for
/// lossless wire round-trips.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct Decimal(rust_decimal::Decimal);

impl Decimal {
  /// The additive identity (`0`).
  pub const ZERO: Self = Self(rust_decimal::Decimal::ZERO);

  /// The multiplicative identity (`1`).
  pub const ONE: Self = Self(rust_decimal::Decimal::ONE);

  /// The value `10`.
  pub const TEN: Self = Self(rust_decimal::Decimal::TEN);

  /// Constructs a `Decimal` from raw 96-bit mantissa parts, sign flag, and base-10 scale (`0..=28`).
  #[inline]
  pub const fn from_parts(lo: u32, mid: u32, hi: u32, negative: bool, scale: u32) -> Self {
    Self(rust_decimal::Decimal::from_parts(
      lo, mid, hi, negative, scale,
    ))
  }

  /// Parses an exact base-10 decimal string without silent precision rounding.
  #[inline]
  pub fn from_str_exact(s: &str) -> Result<Self, ParseDecimalError> {
    rust_decimal::Decimal::from_str_exact(s)
      .map(Self)
      .map_err(ParseDecimalError::new)
  }

  /// Parses a wire decimal string matching `rust_decimal::serde::str` semantics (accepting
  /// scientific notation and rounding fractional tails beyond 28 digits).
  #[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
  #[inline]
  pub(crate) fn from_wire_str(s: &str) -> Result<Self, ParseDecimalError> {
    rust_decimal::Decimal::from_str(s)
      .or_else(|_| rust_decimal::Decimal::from_scientific(s))
      .map(Self)
      .map_err(ParseDecimalError::new)
  }

  /// Constructs a `Decimal` from a scaled signed integer (`unscaled * 10^-decimals`).
  ///
  /// Returns `None` if `decimals > 28` or the value overflows 96-bit decimal precision.
  #[inline]
  pub fn from_scaled_i64(unscaled: i64, decimals: u8) -> Option<Self> {
    rust_decimal::Decimal::try_from_i128_with_scale(i128::from(unscaled), u32::from(decimals))
      .ok()
      .map(Self)
  }

  /// Constructs a `Decimal` from a scaled unsigned integer (`unscaled * 10^-decimals`).
  ///
  /// Returns `None` if `decimals > 28` or the value overflows 96-bit decimal precision.
  #[inline]
  pub fn from_scaled_u64(unscaled: u64, decimals: u8) -> Option<Self> {
    rust_decimal::Decimal::try_from_i128_with_scale(i128::from(unscaled), u32::from(decimals))
      .ok()
      .map(Self)
  }

  /// Returns `true` if the value is zero.
  #[inline]
  pub const fn is_zero(&self) -> bool {
    self.0.is_zero()
  }

  /// Returns `true` if the value is strictly less than zero.
  #[inline]
  pub const fn is_negative(&self) -> bool {
    self.0.is_sign_negative() && !self.0.is_zero()
  }

  /// Returns `true` if the value is strictly greater than zero.
  #[inline]
  pub const fn is_positive(&self) -> bool {
    self.0.is_sign_positive() && !self.0.is_zero()
  }

  /// Returns the number of fractional digits preserved by this value.
  #[inline]
  pub const fn scale(&self) -> u32 {
    self.0.scale()
  }

  /// Returns the absolute value of `self`.
  #[inline]
  pub fn abs(self) -> Self {
    Self(self.0.abs())
  }

  /// Strips trailing fractional zeros (for example, `"100.00"` becomes `"100"`).
  #[inline]
  pub fn normalize(self) -> Self {
    Self(self.0.normalize())
  }

  /// Checked addition, returning `None` on overflow.
  #[inline]
  pub fn checked_add(self, rhs: Self) -> Option<Self> {
    self.0.checked_add(rhs.0).map(Self)
  }

  /// Checked subtraction, returning `None` on overflow.
  #[inline]
  pub fn checked_sub(self, rhs: Self) -> Option<Self> {
    self.0.checked_sub(rhs.0).map(Self)
  }

  /// Checked multiplication, returning `None` on overflow.
  #[inline]
  pub fn checked_mul(self, rhs: Self) -> Option<Self> {
    self.0.checked_mul(rhs.0).map(Self)
  }

  /// Checked division, returning `None` on division by zero or overflow.
  #[inline]
  pub fn checked_div(self, rhs: Self) -> Option<Self> {
    self.0.checked_div(rhs.0).map(Self)
  }
}

impl fmt::Display for Decimal {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    self.0.fmt(f)
  }
}

impl FromStr for Decimal {
  type Err = ParseDecimalError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, ParseDecimalError> {
    Self::from_str_exact(s)
  }
}

impl TryFrom<&str> for Decimal {
  type Error = ParseDecimalError;

  #[inline]
  fn try_from(s: &str) -> Result<Self, ParseDecimalError> {
    Self::from_str_exact(s)
  }
}

impl TryFrom<Utf8Bytes> for Decimal {
  type Error = ParseDecimalError;

  #[inline]
  fn try_from(s: Utf8Bytes) -> Result<Self, ParseDecimalError> {
    Self::from_str_exact(s.as_str())
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
impl TryFrom<std::string::String> for Decimal {
  type Error = ParseDecimalError;

  #[inline]
  fn try_from(s: std::string::String) -> Result<Self, ParseDecimalError> {
    Self::from_str_exact(s.as_str())
  }
}

macro_rules! impl_from_int {
  ($($int:ty),* $(,)?) => {
    $(
      impl From<$int> for Decimal {
        #[inline]
        fn from(value: $int) -> Self {
          Self(rust_decimal::Decimal::from(value))
        }
      }
    )*
  };
}

impl_from_int!(u8, u16, u32, u64, i8, i16, i32, i64);

impl Neg for Decimal {
  type Output = Self;

  #[inline]
  fn neg(self) -> Self::Output {
    Self(-self.0)
  }
}

impl Add for Decimal {
  type Output = Self;

  #[inline]
  fn add(self, rhs: Self) -> Self::Output {
    Self(self.0 + rhs.0)
  }
}

impl Sub for Decimal {
  type Output = Self;

  #[inline]
  fn sub(self, rhs: Self) -> Self::Output {
    Self(self.0 - rhs.0)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{Deserialize, Deserializer, Serialize, Serializer};

  impl Serialize for Decimal {
    #[inline]
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
      S: Serializer,
    {
      rust_decimal::serde::str::serialize(&self.0, serializer)
    }
  }

  impl<'de> Deserialize<'de> for Decimal {
    #[inline]
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
      D: Deserializer<'de>,
    {
      rust_decimal::serde::str::deserialize(deserializer).map(Self)
    }
  }
};

/// Unsigned 64-bit integer encoded on edgeX V2 as either a `0x`-prefixed hexadecimal string
/// (`"0xd0f"`, `"0xf4240"`) or a decimal string / integer (`"3343"`, `"10000000000"`, `3343`).
///
/// Serializes canonically as lowercase `0x`-prefixed hex and accepts `0x`/`0X` hex strings,
/// base-10 decimal strings, and non-negative JSON integers on deserialization.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct HexU64(u64);

impl HexU64 {
  /// Zero (`0x0`).
  pub const ZERO: Self = Self(0);

  /// Creates a [`HexU64`] from a raw `u64`.
  #[inline]
  pub const fn new(value: u64) -> Self {
    Self(value)
  }

  /// Returns the underlying `u64` value.
  #[inline]
  pub const fn get(self) -> u64 {
    self.0
  }

  /// Parses a `0x`/`0X`-prefixed hexadecimal string, falling back to base-10 decimal.
  #[inline]
  pub fn from_hex_or_dec_str(s: &str) -> Result<Self, ParseHexIntError> {
    let parsed = if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
      u64::from_str_radix(hex, 16)
    } else {
      s.parse::<u64>()
    };
    parsed.map(Self).map_err(|_| ParseHexIntError::new())
  }
}

impl From<u64> for HexU64 {
  #[inline]
  fn from(value: u64) -> Self {
    Self(value)
  }
}

impl From<HexU64> for u64 {
  #[inline]
  fn from(value: HexU64) -> Self {
    value.0
  }
}

impl fmt::Display for HexU64 {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "0x{:x}", self.0)
  }
}

impl FromStr for HexU64 {
  type Err = ParseHexIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, ParseHexIntError> {
    Self::from_hex_or_dec_str(s)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error as DeError, Visitor},
  };

  impl Serialize for HexU64 {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serializer.collect_str(&format_args!("0x{:x}", self.0))
    }
  }

  impl<'de> Deserialize<'de> for HexU64 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct HexU64Visitor;

      impl Visitor<'_> for HexU64Visitor {
        type Value = HexU64;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a 0x-prefixed hex string, decimal string, or u64 integer")
        }

        fn visit_u64<E: DeError>(self, value: u64) -> Result<Self::Value, E> {
          Ok(HexU64(value))
        }

        fn visit_i64<E: DeError>(self, value: i64) -> Result<Self::Value, E> {
          u64::try_from(value)
            .map(HexU64)
            .map_err(|_| E::custom(format_args!("negative u64 value `{value}`")))
        }

        fn visit_str<E: DeError>(self, value: &str) -> Result<Self::Value, E> {
          HexU64::from_hex_or_dec_str(value)
            .map_err(|_| E::custom(format_args!("invalid hex or decimal u64 `{value}`")))
        }
      }

      deserializer.deserialize_any(HexU64Visitor)
    }
  }
};

/// Unsigned 128-bit integer encoded on edgeX V2 as either a `0x`-prefixed hexadecimal string
/// or a decimal string / integer (for example, `RiskTier.upperBound` up to `u128::MAX`).
///
/// Serializes canonically as lowercase `0x`-prefixed hex and accepts `0x`/`0X` hex strings,
/// base-10 decimal strings, and non-negative JSON integers on deserialization.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct HexU128(u128);

impl HexU128 {
  /// Zero (`0x0`).
  pub const ZERO: Self = Self(0);

  /// Creates a [`HexU128`] from a raw `u128`.
  #[inline]
  pub const fn new(value: u128) -> Self {
    Self(value)
  }

  /// Returns the underlying `u128` value.
  #[inline]
  pub const fn get(self) -> u128 {
    self.0
  }

  /// Parses a `0x`/`0X`-prefixed hexadecimal string, falling back to base-10 decimal.
  #[inline]
  pub fn from_hex_or_dec_str(s: &str) -> Result<Self, ParseHexIntError> {
    let parsed = if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
      u128::from_str_radix(hex, 16)
    } else {
      s.parse::<u128>()
    };
    parsed.map(Self).map_err(|_| ParseHexIntError::new())
  }
}

impl From<u128> for HexU128 {
  #[inline]
  fn from(value: u128) -> Self {
    Self(value)
  }
}

impl From<HexU128> for u128 {
  #[inline]
  fn from(value: HexU128) -> Self {
    value.0
  }
}

impl fmt::Display for HexU128 {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "0x{:x}", self.0)
  }
}

impl FromStr for HexU128 {
  type Err = ParseHexIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, ParseHexIntError> {
    Self::from_hex_or_dec_str(s)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error as DeError, Visitor},
  };

  impl Serialize for HexU128 {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serializer.collect_str(&format_args!("0x{:x}", self.0))
    }
  }

  impl<'de> Deserialize<'de> for HexU128 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct HexU128Visitor;

      impl Visitor<'_> for HexU128Visitor {
        type Value = HexU128;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a 0x-prefixed hex string, decimal string, or u128 integer")
        }

        fn visit_u64<E: DeError>(self, value: u64) -> Result<Self::Value, E> {
          Ok(HexU128(u128::from(value)))
        }

        fn visit_i64<E: DeError>(self, value: i64) -> Result<Self::Value, E> {
          u128::try_from(value)
            .map(HexU128)
            .map_err(|_| E::custom(format_args!("negative u128 value `{value}`")))
        }

        fn visit_u128<E: DeError>(self, value: u128) -> Result<Self::Value, E> {
          Ok(HexU128(value))
        }

        fn visit_i128<E: DeError>(self, value: i128) -> Result<Self::Value, E> {
          u128::try_from(value)
            .map(HexU128)
            .map_err(|_| E::custom(format_args!("negative u128 value `{value}`")))
        }

        fn visit_str<E: DeError>(self, value: &str) -> Result<Self::Value, E> {
          HexU128::from_hex_or_dec_str(value)
            .map_err(|_| E::custom(format_args!("invalid hex or decimal u128 `{value}`")))
        }
      }

      deserializer.deserialize_any(HexU128Visitor)
    }
  }
};
