//! Core `HttpOperation` trait, multi-host `EncodedRequest` envelope, and uniform
//! `ResponseEnvelope<T>` (`code == "SUCCESS"`) decoders built on `tidecurl_utils`.

#[cfg(any(feature = "std", feature = "alloc"))]
use edgecurl_types::Utf8Bytes;
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use edgecurl_types::{ApiResponse, Empty, EnvelopeError, TimestampMs};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use serde::de::DeserializeOwned;
#[cfg(any(feature = "std", feature = "alloc"))]
use tidecurl_utils::{EncodedBody, HttpMethod};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use tidecurl_utils::{
  HttpStatusError, JsonCodec,
  http::{is_success_status, trim_ascii_whitespace},
};
use vitrina::View;

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use crate::auth::{
  TransportSignRequest, build_transport_sign_request_get, build_transport_sign_request_post,
};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use crate::error::{ApiErrorResponse, DecodeError, EncodeError, SigningError};
#[cfg(any(feature = "std", feature = "alloc"))]
use crate::{endpoints::Endpoints, network::EndpointHost};

/// Authentication layer(s) required by an edgeX V2 REST operation.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), is(attrs(inline)))]
#[non_exhaustive]
pub enum AuthRequirement {
  /// Public unauthenticated endpoint (`/api/v2/public/*`).
  #[view(str = "public")]
  Public,
  /// Private read or cancel endpoint requiring the four `X-edgeX-*` HMAC-SHA256 headers.
  #[view(str = "transport-hmac")]
  TransportHmac,
  /// Private L2 state mutation requiring both `X-edgeX-*` transport HMAC headers AND an embedded
  /// EIP-712 `l2Signature` (`createOrder`, `setMarginMode`, `createTransferOut`, withdrawals,
  /// `submitAssetFlow`).
  #[view(str = "transport-hmac-and-l2-eip712")]
  TransportHmacAndL2Eip712,
}

/// Transport-blind serialized edgeX V2 HTTP request ready for transport dispatch and optional
/// HMAC-SHA256 transport signing.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct EncodedRequest {
  /// Target logical service host (`EndpointHost::PerpsRest` or `EndpointHost::SpotRest`).
  host: EndpointHost,
  /// HTTP method (`GET` or `POST`).
  method: HttpMethod,
  /// Relative path and optional query string joined onto `Endpoints::base_url_for(host)`.
  #[view(get(const = false))]
  path_and_query: Utf8Bytes,
  /// Serialized HTTP request body (`EncodedBody::Empty` or `EncodedBody::Json`).
  body: EncodedBody,
  /// Required transport and/or L2 EIP-712 authentication layers.
  auth: AuthRequirement,
  /// Nominal gateway rate-limit weight.
  weight: u32,
  /// Whether retrying on transport ambiguity is safe without deduplication.
  idempotent: bool,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl EncodedRequest {
  /// Returns `true` if this request requires `X-edgeX-*` transport HMAC-SHA256 headers.
  #[inline]
  pub const fn requires_hmac(&self) -> bool {
    !self.auth.is_public()
  }

  /// Returns `true` if this request also carries an embedded EIP-712 L2 signature.
  #[inline]
  pub const fn requires_l2_signature(&self) -> bool {
    self.auth.is_transport_hmac_and_l2_eip712()
  }

  /// Resolves the complete URL against `endpoints` using this request's logical `host`.
  #[inline]
  pub fn resolve_url(&self, endpoints: &Endpoints) -> Utf8Bytes {
    endpoints.resolve_rest_url(self.host, self.path_and_query.as_str())
  }

  /// Builds the exact [`TransportSignRequest`] (`timestamp + UPPER_METHOD + requestURI +
  /// sorted_params`) for signing this request with `X-edgeX-*` HMAC headers.
  #[cfg(feature = "serde")]
  #[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
  pub fn to_transport_sign_request<C: JsonCodec>(
    &self,
    timestamp: TimestampMs,
    codec: &C,
  ) -> Result<TransportSignRequest, SigningError> {
    if self.body.is_none() {
      Ok(build_transport_sign_request_get(
        timestamp,
        self.method,
        self.path_and_query.as_str(),
      ))
    } else {
      build_transport_sign_request_post(
        timestamp,
        self.method,
        self.path_and_query.as_str(),
        self.body.as_bytes(),
        codec,
      )
    }
  }
}

/// Transport-blind edgeX V2 REST operation encoding requests and decoding uniform
/// [`ApiResponse`] (`ResponseEnvelope`) payloads through a pluggable [`JsonCodec`].
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub trait HttpOperation {
  /// Strongly-typed response decoded on HTTP 2xx + `code == "SUCCESS"`.
  type Response;

  /// Validates invariants and encodes this operation into an [`EncodedRequest`].
  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError>;

  /// Decodes an HTTP response `(status, body)` into [`Self::Response`] or a structured
  /// [`DecodeError`].
  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError>;
}

/// Decodes a non-2xx edgeX V2 REST response into [`DecodeError::Api`] (when the body matches
/// edgeX's uniform `{"code": "...", ...}` envelope) or [`DecodeError::HttpStatus`].
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub fn decode_edgex_error<C: JsonCodec>(status: u16, body: &[u8], codec: &C) -> DecodeError {
  let trimmed = trim_ascii_whitespace(body);
  if !trimmed.is_empty()
    && let Ok(env) = codec.decode_slice::<ApiResponse<Empty>>(trimmed)
    && let Err(EnvelopeError::Api(api_err)) = env.into_optional_data()
  {
    return DecodeError::from(ApiErrorResponse::new(status, *api_err));
  }
  DecodeError::HttpStatus(HttpStatusError::from_bytes(status, body))
}

/// Decodes an edgeX V2 `ApiResponse<T>` and unwraps `data` (`T`), rejecting both non-2xx HTTP
/// statuses and non-`"SUCCESS"` envelopes as [`DecodeError::Api`].
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub fn decode_edgex_response<C: JsonCodec, T: DeserializeOwned>(
  status: u16,
  body: &[u8],
  codec: &C,
) -> Result<T, DecodeError> {
  if !is_success_status(status) {
    return Err(decode_edgex_error(status, body, codec));
  }
  let env: ApiResponse<T> = codec.decode_slice(body)?;
  match env.into_data() {
    Ok(data) => Ok(data),
    Err(EnvelopeError::Api(api_err)) => {
      Err(DecodeError::from(ApiErrorResponse::new(status, *api_err)))
    }
    Err(other) => Err(DecodeError::Envelope(other)),
  }
}

/// Decodes an edgeX V2 `ApiResponse<T>` preserving server metadata (`requestTime`, `responseTime`,
/// `traceId`) while mapping non-`"SUCCESS"` and non-2xx responses to [`DecodeError::Api`].
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub fn decode_edgex_envelope<C: JsonCodec, T: DeserializeOwned>(
  status: u16,
  body: &[u8],
  codec: &C,
) -> Result<ApiResponse<T>, DecodeError> {
  if !is_success_status(status) {
    return Err(decode_edgex_error(status, body, codec));
  }
  let env: ApiResponse<T> = codec.decode_slice(body)?;
  if env.is_error() {
    return match env.into_optional_data() {
      Err(EnvelopeError::Api(api_err)) => {
        Err(DecodeError::from(ApiErrorResponse::new(status, *api_err)))
      }
      Err(other) => Err(DecodeError::Envelope(other)),
      Ok(_) => unreachable!(),
    };
  }
  Ok(env)
}

/// Decodes a void edgeX V2 REST mutation (`code == "SUCCESS"` with `data: null` or `{}`).
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub fn decode_edgex_void<C: JsonCodec>(
  status: u16,
  body: &[u8],
  codec: &C,
) -> Result<(), DecodeError> {
  if !is_success_status(status) {
    return Err(decode_edgex_error(status, body, codec));
  }
  let env: ApiResponse<Empty> = codec.decode_slice(body)?;
  match env.into_optional_data() {
    Ok(_) => Ok(()),
    Err(EnvelopeError::Api(api_err)) => {
      Err(DecodeError::from(ApiErrorResponse::new(status, *api_err)))
    }
    Err(other) => Err(DecodeError::Envelope(other)),
  }
}
