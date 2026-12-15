//! Uniform REST response envelopes, cursor pagination, and parse/validation errors.

#![allow(
  clippy::mutable_key_type,
  reason = "packvec::Utf8Bytes has immutable Eq/Ord/Hash; its internal UnsafeCell is layout-only"
)]

#[cfg(any(feature = "std", feature = "alloc", feature = "serde"))]
use core::fmt;
#[cfg(any(feature = "std", feature = "alloc"))]
use std::{boxed::Box, collections::BTreeMap};

#[cfg(any(feature = "std", feature = "alloc"))]
use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use thiserror::Error;
use vitrina::View;

#[cfg(any(feature = "std", feature = "alloc"))]
use crate::{
  enums::ResponseCode,
  ids::{PageOffset, TimestampMs},
};

/// Empty payload placeholder for void REST mutations (`POST updateLeverageSetting`,
/// `POST setMarginMode`).
///
/// Accepts `null`, `{}`, or unit on deserialization and serializes as `{}`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy)]
pub struct Empty;

#[cfg(feature = "serde")]
const _: () = {
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, MapAccess, Visitor},
    ser::SerializeMap,
  };

  impl Serialize for Empty {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let map = serializer.serialize_map(Some(0))?;
      map.end()
    }
  }

  impl<'de> Deserialize<'de> for Empty {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct EmptyVisitor;

      impl<'de> Visitor<'de> for EmptyVisitor {
        type Value = Empty;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("null or an empty JSON object")
        }

        fn visit_unit<E: DeError>(self) -> Result<Self::Value, E> {
          Ok(Empty)
        }

        fn visit_none<E: DeError>(self) -> Result<Self::Value, E> {
          Ok(Empty)
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          #[cfg(feature = "strict-serde")]
          {
            struct RejectKey;

            impl Visitor<'_> for RejectKey {
              type Value = ();

              fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("no fields")
              }

              fn visit_str<E: DeError>(self, key: &str) -> Result<(), E> {
                Err(E::unknown_field(key, &[]))
              }
            }

            struct RejectKeySeed;

            impl<'de> serde::de::DeserializeSeed<'de> for RejectKeySeed {
              type Value = ();

              fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
                deserializer.deserialize_str(RejectKey)
              }
            }

            if map.next_key_seed(RejectKeySeed)?.is_some() {
              return Err(A::Error::custom("unexpected field in empty object"));
            }
          }
          #[cfg(not(feature = "strict-serde"))]
          while map
            .next_entry::<serde::de::IgnoredAny, serde::de::IgnoredAny>()?
            .is_some()
          {}
          Ok(Empty)
        }
      }

      deserializer.deserialize_any(EmptyVisitor)
    }
  }
};

/// Structured API error extracted from an edgeX V2 [`ApiResponse`] whose `code` is not `"SUCCESS"`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), with(attrs(inline)), get(const, attrs(inline)))]
pub struct ApiError {
  /// Machine-readable edgeX V2 error code.
  code: ResponseCode,
  /// Optional human-readable error message.
  #[view(option, default(value = None), get(const = false))]
  msg: Option<Utf8Bytes>,
  /// Optional key-value error parameter details returned by the server.
  #[view(option, default(value = None))]
  error_param: Option<BTreeMap<Utf8Bytes, Utf8Bytes>>,
  /// Optional request trace identifier for support correlation.
  #[view(option, default(value = None), get(const = false))]
  trace_id: Option<Utf8Bytes>,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl fmt::Display for ApiError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "edgeX API error {}", self.code)?;
    if let Some(ref msg) = self.msg
      && !msg.is_empty()
    {
      write!(f, ": {msg}")?;
    }
    if let Some(ref trace) = self.trace_id
      && !trace.is_empty()
    {
      write!(f, " (traceId={trace})")?;
    }
    Ok(())
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl core::error::Error for ApiError {}

/// Uniform edgeX V2 REST response envelope
/// (`{"code": "SUCCESS" | ..., "data", "errorParam", "msg", "requestTime", "responseTime", "traceId"}`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(
  feature = "serde",
  serde(rename_all = "camelCase", bound(deserialize = "T: Deserialize<'de>"))
)]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ApiResponse<T> {
  /// Top-level status code (`"SUCCESS"` on success, or venue error code string on failure).
  code: ResponseCode,
  /// Endpoint payload (`None` on error or void mutations returning `"data": null`).
  #[view(get(by = as_ref))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  data: Option<T>,
  /// Optional structured error parameter map (`null` on success).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_string_map"
    )
  )]
  error_param: Option<BTreeMap<Utf8Bytes, Utf8Bytes>>,
  /// Optional human-readable error message (`null` on success).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  msg: Option<Utf8Bytes>,
  /// Server request reception timestamp in Unix milliseconds (quoted string on wire).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_ts_ms_empty_as_none"
    )
  )]
  request_time: Option<TimestampMs>,
  /// Server response transmission timestamp in Unix milliseconds (quoted string on wire).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_ts_ms_empty_as_none"
    )
  )]
  response_time: Option<TimestampMs>,
  /// Request correlation trace identifier (may be empty string `""` on public routes).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  trace_id: Option<Utf8Bytes>,
}

/// Alias for [`ApiResponse`] matching the Layer 0 design specification naming.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub type ResponseEnvelope<T> = ApiResponse<T>;

#[cfg(any(feature = "std", feature = "alloc"))]
impl<T> ApiResponse<T> {
  /// Constructs a successful response envelope containing `data`.
  #[inline]
  pub const fn ok(data: T) -> Self {
    Self {
      code: ResponseCode::Success,
      data: Some(data),
      error_param: None,
      msg: None,
      request_time: None,
      response_time: None,
      trace_id: None,
    }
  }

  /// Constructs an error response envelope from `code` and optional message.
  #[inline]
  pub fn err(code: ResponseCode, msg: Option<Utf8Bytes>) -> Self {
    Self {
      code,
      data: None,
      error_param: None,
      msg,
      request_time: None,
      response_time: None,
      trace_id: None,
    }
  }

  /// Returns `true` if `code` is [`ResponseCode::Success`].
  #[inline]
  pub const fn is_success(&self) -> bool {
    self.code.is_success()
  }

  /// Returns `true` if `code` is not [`ResponseCode::Success`].
  #[inline]
  pub const fn is_error(&self) -> bool {
    !self.code.is_success()
  }

  /// Extracts `Ok(data)` when `code == SUCCESS` and `data` is present, or [`EnvelopeError`]
  /// otherwise.
  #[inline]
  pub fn into_data(self) -> Result<T, EnvelopeError> {
    if self.code.is_success() {
      self.data.ok_or(EnvelopeError::MissingData)
    } else {
      Err(EnvelopeError::Api(Box::new(ApiError {
        code: self.code,
        msg: self.msg,
        error_param: self.error_param,
        trace_id: self.trace_id,
      })))
    }
  }

  /// Extracts `Ok(Option<T>)` on `SUCCESS` (supporting void mutations returning `"data": null`)
  /// or [`EnvelopeError::Api`] on failure.
  #[inline]
  pub fn into_optional_data(self) -> Result<Option<T>, EnvelopeError> {
    if self.code.is_success() {
      Ok(self.data)
    } else {
      Err(EnvelopeError::Api(Box::new(ApiError {
        code: self.code,
        msg: self.msg,
        error_param: self.error_param,
        trace_id: self.trace_id,
      })))
    }
  }
}

/// Cursor-paginated data payload returned by edgeX V2 `*Page` endpoints (`getKline`,
/// `getFundingRatePage`, `getActiveOrderPage`, `getHistoryOrderPage`, etc.).
///
/// An empty string `""` in `nextPageOffsetData` indicates the last page and deserializes as `None`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(
  feature = "serde",
  serde(rename_all = "camelCase", bound(deserialize = "T: Deserialize<'de>"))
)]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PageData<T> {
  /// Items returned on this page.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  data_list: ThinVec<T>,
  /// Opaque cursor offset token to pass as `offsetData` for the next page, if any.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_page_offset_empty_as_none"
    )
  )]
  next_page_offset_data: Option<PageOffset>,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl<T> PageData<T> {
  /// Creates a [`PageData`] from `data_list` and an optional next-page cursor token.
  #[inline]
  pub const fn new(data_list: ThinVec<T>, next_page_offset_data: Option<PageOffset>) -> Self {
    Self {
      data_list,
      next_page_offset_data,
    }
  }

  /// Returns `true` if another page is available via `next_page_offset_data`.
  #[inline]
  pub const fn has_next_page(&self) -> bool {
    self.next_page_offset_data.is_some()
  }

  /// Consumes `self` and returns the page items.
  #[inline]
  pub fn into_items(self) -> ThinVec<T> {
    self.data_list
  }

  /// Decomposes `self` into `(data_list, next_page_offset_data)`.
  #[inline]
  pub fn into_parts(self) -> (ThinVec<T>, Option<PageOffset>) {
    (self.data_list, self.next_page_offset_data)
  }
}

/// Error returned when extracting typed data from an [`ApiResponse`] envelope.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum EnvelopeError {
  /// The server returned a non-`SUCCESS` response code.
  #[error(transparent)]
  Api(#[from] Box<ApiError>),
  /// The server returned `code: "SUCCESS"` without a `data` payload where one was required.
  #[error("edgeX API returned code SUCCESS with no data payload")]
  MissingData,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl From<ApiError> for EnvelopeError {
  #[inline]
  fn from(err: ApiError) -> Self {
    Self::Api(Box::new(err))
  }
}

/// Error returned when parsing a [`Decimal`](crate::Decimal) fails.
#[derive(Debug, Clone, PartialEq, Error)]
#[error("invalid decimal value: {0}")]
pub struct ParseDecimalError(rust_decimal::Error);

impl ParseDecimalError {
  #[inline]
  pub(crate) const fn new(inner: rust_decimal::Error) -> Self {
    Self(inner)
  }
}

/// Error returned when parsing a [`HexU64`](crate::HexU64) or [`HexU128`](crate::HexU128) fails.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, Error, View)]
#[error("invalid hexadecimal or decimal unsigned integer")]
#[view(view = copy)]
pub struct ParseHexIntError;

impl ParseHexIntError {
  /// Creates a new [`ParseHexIntError`].
  #[inline]
  pub const fn new() -> Self {
    Self
  }
}

/// Error returned when parsing a closed enumeration from a wire string fails.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("invalid value for {expected}")]
#[view(view = copy, get(const, attrs(inline)))]
pub struct ParseEnumError {
  /// Name of the target enumeration type.
  expected: &'static str,
}

impl ParseEnumError {
  /// Creates a [`ParseEnumError`] naming the expected enum type.
  #[inline]
  pub const fn new(expected: &'static str) -> Self {
    Self { expected }
  }
}

/// Error returned when converting an integer outside `0..=1` into [`MarginMode`](crate::MarginMode).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("invalid margin mode {value}: expected 0 (cross) or 1 (isolated)")]
#[view(view = copy, get(const, attrs(inline)))]
pub struct InvalidMarginModeError {
  /// The rejected raw integer margin mode.
  value: u8,
}

impl InvalidMarginModeError {
  /// Creates an [`InvalidMarginModeError`] for `value`.
  #[inline]
  pub const fn new(value: u8) -> Self {
    Self { value }
  }
}

/// Error returned when parsing or validating an `EvmAddress` fails.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, Error, View)]
#[error("invalid EVM address: expected 0x prefix followed by 40 hex digits")]
#[view(view = copy)]
pub struct InvalidEvmAddressError;

impl InvalidEvmAddressError {
  /// Creates a new [`InvalidEvmAddressError`].
  #[inline]
  pub const fn new() -> Self {
    Self
  }
}

/// Error returned when parsing or validating `HexData` fails.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, Error, View)]
#[error("invalid hex data: expected non-empty ASCII hexadecimal digits")]
#[view(view = copy)]
pub struct InvalidHexDataError;

impl InvalidHexDataError {
  /// Creates a new [`InvalidHexDataError`].
  #[inline]
  pub const fn new() -> Self {
    Self
  }
}
