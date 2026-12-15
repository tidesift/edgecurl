#![allow(
  clippy::mutable_key_type,
  reason = "packvec::Utf8Bytes has immutable Eq/Ord/Hash; its internal UnsafeCell is layout-only"
)]

use core::{fmt, marker::PhantomData};
use std::{collections::BTreeMap, string::String, vec::Vec};

use packvec::Utf8Bytes;
use serde::{
  Deserialize, Deserializer, Serializer,
  de::{
    DeserializeOwned, Error, IntoDeserializer, MapAccess, SeqAccess, Visitor,
    value::{MapAccessDeserializer, MapDeserializer, SeqDeserializer, StringDeserializer},
  },
  ser::SerializeMap,
};

use crate::{
  decimal::{Decimal, HexU64},
  ids::{AccountId, ContractId, EvmAddress, HexData, PageOffset, TimestampMs},
};

struct U64StrOrNumVisitor;

impl Visitor<'_> for U64StrOrNumVisitor {
  type Value = u64;

  fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    formatter.write_str("a u64 integer or decimal string")
  }

  fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
    Ok(value)
  }

  fn visit_i64<E: Error>(self, value: i64) -> Result<Self::Value, E> {
    u64::try_from(value).map_err(|_| E::custom(format_args!("u64 out of range: {value}")))
  }

  fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
    value
      .parse::<u64>()
      .map_err(|_| E::custom(format_args!("invalid u64 string `{value}`")))
  }
}

struct InnerOptU64StrOrNumVisitor;

impl Visitor<'_> for InnerOptU64StrOrNumVisitor {
  type Value = Option<u64>;

  fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    formatter.write_str("an optional u64 integer, decimal string, or empty string")
  }

  fn visit_none<E: Error>(self) -> Result<Self::Value, E> {
    Ok(None)
  }

  fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
    Ok(None)
  }

  fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
    Ok(Some(value))
  }

  fn visit_i64<E: Error>(self, value: i64) -> Result<Self::Value, E> {
    u64::try_from(value)
      .map(Some)
      .map_err(|_| E::custom(format_args!("u64 out of range: {value}")))
  }

  fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
    if value.is_empty() {
      return Ok(None);
    }
    value
      .parse::<u64>()
      .map(Some)
      .map_err(|_| E::custom(format_args!("invalid u64 string `{value}`")))
  }
}

struct OptU64StrOrNumVisitor;

impl<'de> Visitor<'de> for OptU64StrOrNumVisitor {
  type Value = Option<u64>;

  fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    formatter.write_str("an optional u64 integer or decimal string")
  }

  fn visit_none<E: Error>(self) -> Result<Self::Value, E> {
    Ok(None)
  }

  fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
    Ok(None)
  }

  fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
    deserializer.deserialize_any(InnerOptU64StrOrNumVisitor)
  }
}

/// Serializes a `u64` as a quoted decimal string and deserializes from either string or integer.
pub(crate) mod u64_str_or_num {
  use super::*;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(value: &u64, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(value)
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u64, D::Error> {
    deserializer.deserialize_any(U64StrOrNumVisitor)
  }
}

/// Optional `u64` serialized as a quoted decimal string; accepts `null`, `""`, string, or integer.
pub(crate) mod opt_u64_str_or_num {
  use super::*;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &Option<u64>,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    match value {
      Some(v) => serializer.collect_str(v),
      None => serializer.serialize_none(),
    }
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Option<u64>, D::Error> {
    deserializer.deserialize_option(OptU64StrOrNumVisitor)
  }
}

/// Optional `u32` serialized as a quoted decimal string; accepts `null`, `""`, string, or integer.
pub(crate) mod opt_u32_str_or_num {
  use super::*;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &Option<u32>,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    match value {
      Some(v) => serializer.collect_str(v),
      None => serializer.serialize_none(),
    }
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Option<u32>, D::Error> {
    match deserializer.deserialize_option(OptU64StrOrNumVisitor)? {
      None => Ok(None),
      Some(v) => u32::try_from(v)
        .map(Some)
        .map_err(|_| D::Error::custom(format_args!("u32 out of range: {v}"))),
    }
  }
}

/// Serializes an optional `u64`-backed ID as a quoted decimal string; accepts `null`, `""`, string,
/// or integer.
pub(crate) mod opt_u64_id_empty_as_none {
  use super::*;

  #[inline]
  pub(crate) fn serialize<T, S>(value: &Option<T>, serializer: S) -> Result<S::Ok, S::Error>
  where
    T: Copy + Into<u64>,
    S: Serializer,
  {
    match *value {
      Some(v) => serializer.collect_str(&v.into()),
      None => serializer.serialize_none(),
    }
  }

  #[inline]
  pub(crate) fn deserialize<'de, T, D>(deserializer: D) -> Result<Option<T>, D::Error>
  where
    T: From<u64>,
    D: Deserializer<'de>,
  {
    deserializer
      .deserialize_option(OptU64StrOrNumVisitor)
      .map(|opt| opt.map(T::from))
  }
}

/// Serializes a [`ContractId`] as a JSON integer (`30000010`) and deserializes from integer or string.
pub(crate) mod contract_id_as_int {
  use super::*;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &ContractId,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    serializer.serialize_u64(value.get())
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<ContractId, D::Error> {
    deserializer
      .deserialize_any(U64StrOrNumVisitor)
      .map(ContractId::new)
  }
}

/// Serializes an [`AccountId`] as a JSON integer (`0`) and deserializes from integer or string.
pub(crate) mod account_id_as_int {
  use super::*;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &AccountId,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    serializer.serialize_u64(value.get())
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<AccountId, D::Error> {
    deserializer
      .deserialize_any(U64StrOrNumVisitor)
      .map(AccountId::new)
  }
}

struct I64StrOrNumVisitor;

impl Visitor<'_> for I64StrOrNumVisitor {
  type Value = i64;

  fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    formatter.write_str("an i64 timestamp integer or decimal string")
  }

  fn visit_i64<E: Error>(self, value: i64) -> Result<Self::Value, E> {
    Ok(value)
  }

  fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
    i64::try_from(value).map_err(|_| E::custom(format_args!("i64 out of range: {value}")))
  }

  fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
    value
      .parse::<i64>()
      .map_err(|_| E::custom(format_args!("invalid i64 timestamp string `{value}`")))
  }
}

/// Serializes a [`TimestampMs`] as a JSON integer (`1773832863190`) and deserializes integer or string.
pub(crate) mod ts_ms_as_int {
  use super::*;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &TimestampMs,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    serializer.serialize_i64(value.as_millis())
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<TimestampMs, D::Error> {
    deserializer
      .deserialize_any(I64StrOrNumVisitor)
      .map(TimestampMs::new)
  }
}

/// Optional [`TimestampMs`] accepting `null`, `""`, quoted string, or integer; serializes as quoted string.
pub(crate) mod opt_ts_ms_empty_as_none {
  use super::*;

  struct InnerVisitor;

  impl Visitor<'_> for InnerVisitor {
    type Value = Option<TimestampMs>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
      formatter.write_str("a Unix millisecond timestamp string, integer, empty string, or null")
    }

    fn visit_none<E: Error>(self) -> Result<Self::Value, E> {
      Ok(None)
    }

    fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
      Ok(None)
    }

    fn visit_i64<E: Error>(self, value: i64) -> Result<Self::Value, E> {
      Ok(Some(TimestampMs::new(value)))
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
      i64::try_from(value)
        .map(|v| Some(TimestampMs::new(v)))
        .map_err(|_| E::custom(format_args!("millisecond timestamp out of range: {value}")))
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
      if value.is_empty() {
        return Ok(None);
      }
      value
        .parse::<i64>()
        .map(|v| Some(TimestampMs::new(v)))
        .map_err(|_| E::custom(format_args!("invalid timestamp string `{value}`")))
    }
  }

  struct OptVisitor;

  impl<'de> Visitor<'de> for OptVisitor {
    type Value = Option<TimestampMs>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
      formatter.write_str("an optional Unix millisecond timestamp")
    }

    fn visit_none<E: Error>(self) -> Result<Self::Value, E> {
      Ok(None)
    }

    fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
      Ok(None)
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
      deserializer.deserialize_any(InnerVisitor)
    }
  }

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &Option<TimestampMs>,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    match value {
      Some(v) => serializer.collect_str(&v.as_millis()),
      None => serializer.serialize_none(),
    }
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Option<TimestampMs>, D::Error> {
    deserializer.deserialize_option(OptVisitor)
  }
}

/// Optional [`Decimal`] treating empty string `""` and `null` as `None`.
pub(crate) mod opt_decimal_empty_as_none {
  use super::*;

  struct InnerVisitor;

  impl Visitor<'_> for InnerVisitor {
    type Value = Option<Decimal>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
      formatter.write_str("a decimal string, empty string, or null")
    }

    fn visit_none<E: Error>(self) -> Result<Self::Value, E> {
      Ok(None)
    }

    fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
      Ok(None)
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
      if value.is_empty() {
        return Ok(None);
      }
      Decimal::from_wire_str(value)
        .map(Some)
        .map_err(|_| E::custom(format_args!("invalid decimal string `{value}`")))
    }
  }

  struct OptVisitor;

  impl<'de> Visitor<'de> for OptVisitor {
    type Value = Option<Decimal>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
      formatter.write_str("an optional decimal string")
    }

    fn visit_none<E: Error>(self) -> Result<Self::Value, E> {
      Ok(None)
    }

    fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
      Ok(None)
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
      deserializer.deserialize_any(InnerVisitor)
    }
  }

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &Option<Decimal>,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    match value {
      Some(v) => serde::Serialize::serialize(v, serializer),
      None => serializer.serialize_none(),
    }
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Option<Decimal>, D::Error> {
    deserializer.deserialize_option(OptVisitor)
  }
}

/// Optional [`PageOffset`] treating empty string `""` and `null` as `None`.
pub(crate) mod opt_page_offset_empty_as_none {
  use super::*;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &Option<PageOffset>,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    match value {
      Some(v) => serializer.serialize_str(v.as_str()),
      None => serializer.serialize_none(),
    }
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Option<PageOffset>, D::Error> {
    let raw: Option<Utf8Bytes> = Option::deserialize(deserializer)?;
    Ok(raw.and_then(|s| {
      if s.is_empty() {
        None
      } else {
        Some(PageOffset::new(s))
      }
    }))
  }
}

/// Optional [`EvmAddress`] treating empty string `""` and `null` as `None`.
pub(crate) mod opt_evm_address_empty_as_none {
  use super::*;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &Option<EvmAddress>,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    match value {
      Some(v) => serializer.serialize_str(v.as_str()),
      None => serializer.serialize_none(),
    }
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Option<EvmAddress>, D::Error> {
    let raw: Option<Utf8Bytes> = Option::deserialize(deserializer)?;
    Ok(raw.and_then(|s| {
      if s.is_empty() {
        None
      } else {
        Some(EvmAddress::new(s))
      }
    }))
  }
}

/// Optional [`HexData`] treating empty string `""` and `null` as `None`.
pub(crate) mod opt_hex_data_empty_as_none {
  use super::*;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &Option<HexData>,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    match value {
      Some(v) => serializer.serialize_str(v.as_str()),
      None => serializer.serialize_none(),
    }
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Option<HexData>, D::Error> {
    let raw: Option<Utf8Bytes> = Option::deserialize(deserializer)?;
    Ok(raw.and_then(|s| {
      if s.is_empty() {
        None
      } else {
        Some(HexData::new(s))
      }
    }))
  }
}

/// Optional [`HexU64`] treating empty string `""` and `null` as `None`.
pub(crate) mod opt_hex_u64_empty_as_none {
  use super::*;

  struct InnerVisitor;

  impl Visitor<'_> for InnerVisitor {
    type Value = Option<HexU64>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
      formatter.write_str("a hex or decimal u64 string, integer, empty string, or null")
    }

    fn visit_none<E: Error>(self) -> Result<Self::Value, E> {
      Ok(None)
    }

    fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
      Ok(None)
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
      Ok(Some(HexU64::new(value)))
    }

    fn visit_i64<E: Error>(self, value: i64) -> Result<Self::Value, E> {
      u64::try_from(value)
        .map(|v| Some(HexU64::new(v)))
        .map_err(|_| E::custom(format_args!("negative u64 value `{value}`")))
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
      if value.is_empty() {
        return Ok(None);
      }
      HexU64::from_hex_or_dec_str(value)
        .map(Some)
        .map_err(|_| E::custom(format_args!("invalid hex or decimal u64 `{value}`")))
    }
  }

  struct OptVisitor;

  impl<'de> Visitor<'de> for OptVisitor {
    type Value = Option<HexU64>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
      formatter.write_str("an optional hex or decimal u64")
    }

    fn visit_none<E: Error>(self) -> Result<Self::Value, E> {
      Ok(None)
    }

    fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
      Ok(None)
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
      deserializer.deserialize_any(InnerVisitor)
    }
  }

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &Option<HexU64>,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    match value {
      Some(v) => serde::Serialize::serialize(v, serializer),
      None => serializer.serialize_none(),
    }
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Option<HexU64>, D::Error> {
    deserializer.deserialize_option(OptVisitor)
  }
}

/// Optional string-keyed map (such as `ApiResponse.errorParam`) that stringifies scalar JSON values
/// cleanly without failing on numeric or boolean parameter values.
pub(crate) mod opt_string_map {
  use super::*;

  struct ScalarAsUtf8Bytes(Utf8Bytes);

  impl<'de> Deserialize<'de> for ScalarAsUtf8Bytes {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct ScalarVisitor;

      impl Visitor<'_> for ScalarVisitor {
        type Value = ScalarAsUtf8Bytes;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a string, number, boolean, or null")
        }

        fn visit_str<E: Error>(self, v: &str) -> Result<Self::Value, E> {
          Ok(ScalarAsUtf8Bytes(Utf8Bytes::copy_from_str(v)))
        }

        fn visit_string<E: Error>(self, v: String) -> Result<Self::Value, E> {
          Ok(ScalarAsUtf8Bytes(crate::utf8_from_string(v)))
        }

        fn visit_i64<E: Error>(self, v: i64) -> Result<Self::Value, E> {
          Ok(ScalarAsUtf8Bytes(packvec::format_utf8bytes!("{v}")))
        }

        fn visit_u64<E: Error>(self, v: u64) -> Result<Self::Value, E> {
          Ok(ScalarAsUtf8Bytes(packvec::format_utf8bytes!("{v}")))
        }

        fn visit_f64<E: Error>(self, v: f64) -> Result<Self::Value, E> {
          Ok(ScalarAsUtf8Bytes(packvec::format_utf8bytes!("{v}")))
        }

        fn visit_bool<E: Error>(self, v: bool) -> Result<Self::Value, E> {
          Ok(ScalarAsUtf8Bytes(Utf8Bytes::from_static(if v {
            "true"
          } else {
            "false"
          })))
        }

        fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
          Ok(ScalarAsUtf8Bytes(Utf8Bytes::new()))
        }

        fn visit_none<E: Error>(self) -> Result<Self::Value, E> {
          Ok(ScalarAsUtf8Bytes(Utf8Bytes::new()))
        }
      }

      deserializer.deserialize_any(ScalarVisitor)
    }
  }

  struct MapVisitor;

  impl<'de> Visitor<'de> for MapVisitor {
    type Value = Option<BTreeMap<Utf8Bytes, Utf8Bytes>>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
      formatter.write_str("null or an object mapping parameter names to values")
    }

    fn visit_none<E: Error>(self) -> Result<Self::Value, E> {
      Ok(None)
    }

    fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
      Ok(None)
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
      struct InnerMapVisitor;

      impl<'de> Visitor<'de> for InnerMapVisitor {
        type Value = BTreeMap<Utf8Bytes, Utf8Bytes>;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a JSON object")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          let mut out = BTreeMap::new();
          while let Some((k, v)) = map.next_entry::<Utf8Bytes, ScalarAsUtf8Bytes>()? {
            out.insert(k, v.0);
          }
          Ok(out)
        }
      }

      deserializer.deserialize_map(InnerMapVisitor).map(Some)
    }
  }

  pub(crate) fn serialize<S: Serializer>(
    value: &Option<BTreeMap<Utf8Bytes, Utf8Bytes>>,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    match value {
      Some(map) => {
        let mut ser = serializer.serialize_map(Some(map.len()))?;
        for (k, v) in map {
          ser.serialize_entry(k.as_str(), v.as_str())?;
        }
        ser.end()
      }
      None => serializer.serialize_none(),
    }
  }

  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Option<BTreeMap<Utf8Bytes, Utf8Bytes>>, D::Error> {
    deserializer.deserialize_option(MapVisitor)
  }
}

/// Owned value buffer used only when a JSON object places a discriminator-dependent payload
/// (`content`, `data`) before its tag (`type`, `channel`).
///
/// Preserves exact entry order and duplicate map keys via `Vec<(Self, Self)>` so inner
/// `Deserialize` implementations enforce `strict-serde` duplicate/unknown-field rules identically
/// to the zero-allocation streaming fast path.
pub(crate) enum BufferedValue {
  Null,
  Bool(bool),
  I64(i64),
  U64(u64),
  I128(i128),
  U128(u128),
  F64(f64),
  Char(char),
  Str(String),
  Bytes(Vec<u8>),
  Seq(Vec<Self>),
  Map(Vec<(Self, Self)>),
}

impl BufferedValue {
  #[inline]
  pub(crate) fn deserialize_into<T, E>(self) -> Result<T, E>
  where
    T: DeserializeOwned,
    E: Error,
  {
    T::deserialize(BufferedDeserializer::<E>::new(self))
  }
}

impl<'de> Deserialize<'de> for BufferedValue {
  fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
    struct BufferedValueVisitor;

    impl<'de> Visitor<'de> for BufferedValueVisitor {
      type Value = BufferedValue;

      fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("any valid value")
      }

      fn visit_bool<E: Error>(self, v: bool) -> Result<Self::Value, E> {
        Ok(BufferedValue::Bool(v))
      }

      fn visit_i64<E: Error>(self, v: i64) -> Result<Self::Value, E> {
        Ok(BufferedValue::I64(v))
      }

      fn visit_u64<E: Error>(self, v: u64) -> Result<Self::Value, E> {
        Ok(BufferedValue::U64(v))
      }

      fn visit_i128<E: Error>(self, v: i128) -> Result<Self::Value, E> {
        Ok(BufferedValue::I128(v))
      }

      fn visit_u128<E: Error>(self, v: u128) -> Result<Self::Value, E> {
        Ok(BufferedValue::U128(v))
      }

      fn visit_f64<E: Error>(self, v: f64) -> Result<Self::Value, E> {
        Ok(BufferedValue::F64(v))
      }

      fn visit_char<E: Error>(self, v: char) -> Result<Self::Value, E> {
        Ok(BufferedValue::Char(v))
      }

      fn visit_str<E: Error>(self, v: &str) -> Result<Self::Value, E> {
        Ok(BufferedValue::Str(String::from(v)))
      }

      fn visit_string<E: Error>(self, v: String) -> Result<Self::Value, E> {
        Ok(BufferedValue::Str(v))
      }

      fn visit_bytes<E: Error>(self, v: &[u8]) -> Result<Self::Value, E> {
        Ok(BufferedValue::Bytes(Vec::from(v)))
      }

      fn visit_byte_buf<E: Error>(self, v: Vec<u8>) -> Result<Self::Value, E> {
        Ok(BufferedValue::Bytes(v))
      }

      fn visit_none<E: Error>(self) -> Result<Self::Value, E> {
        Ok(BufferedValue::Null)
      }

      fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        BufferedValue::deserialize(deserializer)
      }

      fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
        Ok(BufferedValue::Null)
      }

      fn visit_newtype_struct<D: Deserializer<'de>>(
        self,
        deserializer: D,
      ) -> Result<Self::Value, D::Error> {
        BufferedValue::deserialize(deserializer)
      }

      fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut items = Vec::with_capacity(seq.size_hint().unwrap_or(0).min(1024));
        while let Some(elem) = seq.next_element()? {
          items.push(elem);
        }
        Ok(BufferedValue::Seq(items))
      }

      fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut entries = Vec::with_capacity(map.size_hint().unwrap_or(0).min(1024));
        while let Some(entry) = map.next_entry()? {
          entries.push(entry);
        }
        Ok(BufferedValue::Map(entries))
      }
    }

    deserializer.deserialize_any(BufferedValueVisitor)
  }
}

pub(crate) struct BufferedDeserializer<E> {
  value: BufferedValue,
  _error: PhantomData<fn() -> E>,
}

impl<E> BufferedDeserializer<E> {
  #[inline]
  fn new(value: BufferedValue) -> Self {
    Self {
      value,
      _error: PhantomData,
    }
  }
}

impl<E: Error> IntoDeserializer<'_, E> for BufferedValue {
  type Deserializer = BufferedDeserializer<E>;

  #[inline]
  fn into_deserializer(self) -> Self::Deserializer {
    BufferedDeserializer::new(self)
  }
}

impl<'de, E: Error> Deserializer<'de> for BufferedDeserializer<E> {
  type Error = E;

  fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    match self.value {
      BufferedValue::Null => visitor.visit_unit(),
      BufferedValue::Bool(v) => visitor.visit_bool(v),
      BufferedValue::I64(v) => visitor.visit_i64(v),
      BufferedValue::U64(v) => visitor.visit_u64(v),
      BufferedValue::I128(v) => visitor.visit_i128(v),
      BufferedValue::U128(v) => visitor.visit_u128(v),
      BufferedValue::F64(v) => visitor.visit_f64(v),
      BufferedValue::Char(v) => visitor.visit_char(v),
      BufferedValue::Str(v) => visitor.visit_string(v),
      BufferedValue::Bytes(v) => visitor.visit_byte_buf(v),
      BufferedValue::Seq(items) => visitor.visit_seq(SeqDeserializer::new(items.into_iter())),
      BufferedValue::Map(entries) => visitor.visit_map(MapDeserializer::new(entries.into_iter())),
    }
  }

  fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    match self.value {
      BufferedValue::Null => visitor.visit_none(),
      other => visitor.visit_some(Self::new(other)),
    }
  }

  fn deserialize_newtype_struct<V: Visitor<'de>>(
    self,
    _name: &'static str,
    visitor: V,
  ) -> Result<V::Value, Self::Error> {
    visitor.visit_newtype_struct(self)
  }

  fn deserialize_enum<V: Visitor<'de>>(
    self,
    _name: &'static str,
    _variants: &'static [&'static str],
    visitor: V,
  ) -> Result<V::Value, Self::Error> {
    match self.value {
      BufferedValue::Str(s) => visitor.visit_enum(StringDeserializer::new(s)),
      BufferedValue::Map(entries) => visitor.visit_enum(MapAccessDeserializer::new(
        MapDeserializer::new(entries.into_iter()),
      )),
      other => Self::new(other).deserialize_any(visitor),
    }
  }

  fn deserialize_ignored_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    drop(self.value);
    visitor.visit_unit()
  }

  serde::forward_to_deserialize_any! {
    bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
    bytes byte_buf unit unit_struct seq tuple tuple_struct map struct identifier
  }
}
