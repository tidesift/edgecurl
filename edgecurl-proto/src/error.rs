//! Protocol encoding, decoding, signing, endpoint validation, and WebSocket errors for edgeX V2.

#[cfg(any(feature = "std", feature = "alloc"))]
use std::boxed::Box;

#[cfg(any(feature = "std", feature = "alloc"))]
use edgecurl_types::{ApiError, EnvelopeError, ResponseCode, Utf8Bytes, ws::WsError};
use edgecurl_types::{InvalidEvmAddressError, InvalidHexDataError, InvalidMarginModeError};
use thiserror::Error;
use tidecurl_utils::EndpointUrlError;
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use tidecurl_utils::JsonError;
#[cfg(any(feature = "std", feature = "alloc"))]
use tidecurl_utils::{HttpStatusError, SequenceGap};
use vitrina::View;

/// Identifies which edgeX V2 endpoint URL field failed strict RFC 3986 validation.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), is(attrs(inline)))]
#[non_exhaustive]
pub enum EndpointUrlField {
  /// Perps V2 REST base URL (`https://edgex-prod-v2.edgex.exchange`).
  #[view(str = "perps_rest_url")]
  PerpsRest,
  /// Unified Asset / Spot REST base URL (`https://spot.edgex.exchange`).
  #[view(str = "spot_rest_url")]
  SpotRest,
  /// Public WebSocket URL (`/api/v1/public/ws`).
  #[view(str = "public_ws_url")]
  PublicWs,
  /// Private WebSocket base URL (`/api/v1/private/ws`).
  #[view(str = "private_ws_url")]
  PrivateWs,
}

impl core::fmt::Display for EndpointUrlField {
  #[inline]
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    f.write_str(self.as_str())
  }
}

/// Invalid edgeX V2 endpoint URL configuration override.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("invalid {field}: {reason}")]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct EndpointConfigError {
  /// Endpoint field that failed validation.
  field: EndpointUrlField,
  /// Underlying strict RFC 3986 validation failure.
  #[source]
  reason: EndpointUrlError,
}

/// Structured edgeX V2 REST API error response pairing HTTP status with [`ApiError`].
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("HTTP {status}: {error}")]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct ApiErrorResponse {
  /// Raw HTTP status code returned by edgeX V2.
  status: u16,
  /// Structured error extracted from the `ResponseEnvelope`.
  #[source]
  error: ApiError,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl ApiErrorResponse {
  /// Returns the machine-readable edgeX [`ResponseCode`].
  #[inline]
  pub const fn code(&self) -> &ResponseCode {
    self.error.code()
  }

  /// Returns the optional human-readable server error message.
  #[inline]
  pub fn msg(&self) -> Option<&str> {
    self.error.msg()
  }

  /// Returns the optional server correlation `traceId`.
  #[inline]
  pub fn trace_id(&self) -> Option<&str> {
    self.error.trace_id()
  }

  /// Returns `true` if this error indicates HTTP `429` or `RATE_LIMIT_EXCEEDED`.
  #[inline]
  pub const fn is_rate_limit(&self) -> bool {
    self.status == 429 || self.error.code().is_rate_limit_exceeded()
  }

  /// Returns `true` if this error indicates HTTP `401`/`403` or `SIGNATURE_ERROR`.
  #[inline]
  pub const fn is_auth_error(&self) -> bool {
    self.status == 401 || self.status == 403 || self.error.code().is_signature_error()
  }
}

/// Error returned while validating or encoding an edgeX V2 REST or WebSocket request.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum EncodeError {
  /// JSON serialization failed.
  #[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
  )]
  #[error("json encode error: {0}")]
  Json(#[from] JsonError),
  /// EVM address failed `0x` + 40 hex digit validation.
  #[error("{0}")]
  InvalidEvmAddress(#[from] InvalidEvmAddressError),
  /// Hex payload failed ASCII hex validation.
  #[error("{0}")]
  InvalidHexData(#[from] InvalidHexDataError),
  /// Margin mode integer outside `0..=1`.
  #[error("{0}")]
  InvalidMarginMode(#[from] InvalidMarginModeError),
  /// Request parameter violated an edgeX V2 protocol invariant.
  #[cfg(any(feature = "std", feature = "alloc"))]
  #[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
  #[error("invalid request parameter: {0}")]
  InvalidParameter(Utf8Bytes),
}

/// Error returned while decoding an edgeX V2 REST or WebSocket response.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum DecodeError {
  /// JSON deserialization failed.
  #[cfg(feature = "serde")]
  #[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
  #[error("json decode error: {0}")]
  Json(#[from] JsonError),
  /// Structured edgeX V2 REST API error response.
  #[error("{0}")]
  Api(#[from] Box<ApiErrorResponse>),
  /// `ResponseEnvelope` returned a non-`SUCCESS` code or omitted required `data`.
  #[error("{0}")]
  Envelope(#[from] EnvelopeError),
  /// Non-2xx HTTP status with an unstructured response body.
  #[error("{0}")]
  HttpStatus(#[from] HttpStatusError),
  /// Expected UTF-8 payload contained invalid bytes.
  #[error("invalid UTF-8 payload: {0}")]
  InvalidUtf8(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl From<ApiErrorResponse> for DecodeError {
  #[inline]
  fn from(err: ApiErrorResponse) -> Self {
    Self::Api(Box::new(err))
  }
}

/// Error returned by the zero-crypto edgeX V2 transport HMAC and EIP-712 L2 signing seams.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum SigningError {
  /// JSON serialization or flattening failed.
  #[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
  )]
  #[error("canonical json error: {0}")]
  Json(#[from] JsonError),
  /// EVM address failed validation.
  #[error("{0}")]
  InvalidEvmAddress(#[from] InvalidEvmAddressError),
  /// Signature or hex data failed validation.
  #[error("{0}")]
  InvalidHexData(#[from] InvalidHexDataError),
  /// Signable payload violated an edgeX V2 invariant before signing.
  #[cfg(any(feature = "std", feature = "alloc"))]
  #[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
  #[error("invalid signable payload: {0}")]
  InvalidParameter(Utf8Bytes),
  /// External cryptographic signer implementation returned an error.
  #[cfg(any(feature = "std", feature = "alloc"))]
  #[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
  #[error("signer failed: {0}")]
  SignerFailed(Utf8Bytes),
}

/// Error returned while driving `WsPublicSession` or `WsPrivateSession`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsProtocolError {
  /// Outbound frame failed validation or encoding.
  #[error("ws encode error: {0}")]
  Encode(#[from] EncodeError),
  /// Inbound frame failed UTF-8 or JSON decoding.
  #[error("ws decode error: {0}")]
  Decode(#[from] DecodeError),
  /// Server emitted a `{"type": "error", ...}` frame.
  #[error("{0}")]
  ServerError(Box<WsError>),
  /// Incremental WebSocket version jumped ahead without a covering snapshot.
  #[error("WebSocket sequence gap: expected {}, received {}", .0.expected(), .0.received())]
  SequenceGap(SequenceGap),
  /// Cannot transmit a client frame while disconnected.
  #[error("WebSocket session is not connected")]
  NotConnected,
}
