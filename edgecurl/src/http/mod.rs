//! Synchronous and asynchronous HTTP clients for edgeX V2 Perps REST (`/api/v2/*`) and Unified
//! Asset / Spot REST (`/api/v1/private/unified-asset/*`) APIs built on [`tidecurl_transport`] and
//! [`edgecurl_proto`].

use core::fmt;
use std::sync::Arc;

use edgecurl_proto::{
  DecodeError, EdgeXTransportSigner, EncodeError, EncodedRequest, EndpointConfigError,
  EndpointOptions, Endpoints, Environment, SigningError, TransportAuthHeaders,
  network::{API_KEY_HEADER, PASSPHRASE_HEADER, SIGNATURE_HEADER, TIMESTAMP_HEADER},
};
#[cfg(feature = "serde")]
use edgecurl_proto::{DefaultJsonCodec, HttpOperation, JsonCodec, sign_transport_request};
#[cfg(feature = "serde")]
use edgecurl_types::TimestampMs;
pub use tidecurl_transport::FailedResponse;
#[cfg(any(feature = "ureq", feature = "reqwest"))]
use tidecurl_transport::HttpClientOptions;
#[cfg(feature = "reqwest")]
use tidecurl_transport::ReqwestTransport;
#[cfg(feature = "ureq")]
use tidecurl_transport::UreqTransport;
#[cfg(feature = "serde")]
use tidecurl_transport::http_types::Response;
use tidecurl_transport::{
  AsyncHttpTransport, HttpOptionsError, RawHttpRequest, RawHttpResponse, SyncHttpTransport,
  http_types::header::CONTENT_TYPE,
};
use vitrina::View;

/// Error returned by [`SyncHttpClient`] and [`AsyncHttpClient`].
#[derive(Debug, thiserror::Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum HttpClientError<E> {
  /// edgeX endpoint configuration validation failed.
  #[error("invalid edgeX endpoint configuration: {0}")]
  EndpointConfig(#[from] EndpointConfigError),

  /// HTTP transport option or header validation failed.
  #[error("invalid HTTP client options or header: {0}")]
  Options(#[from] HttpOptionsError),

  /// Encoding the edgeX HTTP operation failed before any network I/O.
  #[error("failed to encode edgeX HTTP request: {0}")]
  Encode(#[from] EncodeError),

  /// Signing an authenticated edgeX HTTP request failed before any network I/O.
  #[error("failed to sign edgeX HTTP request: {0}")]
  Signing(#[from] SigningError),

  /// A private edgeX operation was executed without a configured [`EdgeXTransportSigner`].
  #[error("private edgeX HTTP operation requires a configured transport signer")]
  MissingTransportSigner,

  /// The backing HTTP transport failed (DNS, TCP, TLS, timeout, or I/O error).
  #[error("HTTP transport failed: {0}")]
  Transport(#[source] E),

  /// Decoding the HTTP response status or body failed.
  ///
  /// Holds a [`FailedResponse`] wrapping [`DecodeError`] so callers retain the full HTTP status,
  /// version, response headers, and raw body bytes alongside the protocol error.
  #[error("failed to decode edgeX HTTP response: {0}")]
  Decode(#[from] FailedResponse<DecodeError>),
}

#[cfg(feature = "serde")]
fn current_timestamp_ms() -> TimestampMs {
  let millis = std::time::SystemTime::now()
    .duration_since(std::time::UNIX_EPOCH)
    .map_or(0, |elapsed| {
      i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
    });
  TimestampMs::new(millis)
}

/// Converts a protocol-layer [`EncodedRequest`] and optional [`TransportAuthHeaders`] into a
/// wire-ready [`RawHttpRequest`] targeting `endpoints`.
///
/// Automatically routes the request URL to either `EndpointHost::PerpsRest` or
/// `EndpointHost::SpotRest`, attaches `Content-Type` for non-empty bodies, and marks
/// `X-edgeX-Api-Key`, `X-edgeX-Passphrase`, and `X-edgeX-Signature` as sensitive so they are
/// redacted in `Debug` output.
pub fn build_raw_request(
  endpoints: &Endpoints,
  request: &EncodedRequest,
  auth: Option<&TransportAuthHeaders>,
) -> Result<RawHttpRequest, HttpOptionsError> {
  let url = request.resolve_url(endpoints);
  let body = request.body().clone();
  let content_type = body.content_type();

  let mut raw = RawHttpRequest::new(request.method(), url.as_str()).with_body(body);
  if let Some(ct) = content_type {
    raw = raw.try_with_header(CONTENT_TYPE.as_str(), ct)?;
  }
  if let Some(headers) = auth {
    raw = raw
      .try_with_sensitive_header(API_KEY_HEADER, headers.api_key())?
      .try_with_sensitive_header(PASSPHRASE_HEADER, headers.passphrase())?
      .try_with_header(TIMESTAMP_HEADER, headers.timestamp())?
      .try_with_sensitive_header(SIGNATURE_HEADER, headers.signature())?;
  }
  Ok(raw)
}

/// Synchronous edgeX V2 HTTP client backed by any [`SyncHttpTransport`].
#[derive(Clone)]
pub struct SyncHttpClient<T> {
  endpoints: Endpoints,
  transport_signer: Option<Arc<dyn EdgeXTransportSigner + Send + Sync>>,
  clock_offset_ms: i64,
  transport: T,
}

impl<T: fmt::Debug> fmt::Debug for SyncHttpClient<T> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_struct("SyncHttpClient")
      .field("endpoints", &self.endpoints)
      .field("has_transport_signer", &self.transport_signer.is_some())
      .field("clock_offset_ms", &self.clock_offset_ms)
      .field("transport", &self.transport)
      .finish()
  }
}

impl<T> SyncHttpClient<T> {
  /// Constructs a client targeting validated `endpoints` using `transport`.
  #[inline]
  pub const fn new(endpoints: Endpoints, transport: T) -> Self {
    Self {
      endpoints,
      transport_signer: None,
      clock_offset_ms: 0,
      transport,
    }
  }

  /// Constructs a client targeting the canonical URLs of `environment` using `transport`.
  #[inline]
  pub fn official(environment: Environment, transport: T) -> Self {
    Self::new(Endpoints::for_environment(environment), transport)
  }

  /// Validates `options` and constructs a client using `transport`.
  #[inline]
  pub fn from_endpoint_options(
    options: &EndpointOptions,
    transport: T,
  ) -> Result<Self, EndpointConfigError> {
    Ok(Self::new(options.resolve()?, transport))
  }

  /// Attaches an [`EdgeXTransportSigner`] used automatically for private HMAC-authenticated
  /// operations executed through `execute` / `execute_with_codec`.
  #[must_use]
  #[inline]
  pub fn with_transport_signer<S>(mut self, signer: S) -> Self
  where
    S: EdgeXTransportSigner + Send + Sync + 'static,
  {
    self.transport_signer = Some(Arc::new(signer));
    self
  }

  /// Attaches a shared [`EdgeXTransportSigner`] trait object used automatically for private
  /// HMAC-authenticated operations.
  #[must_use]
  #[inline]
  pub fn with_shared_transport_signer(
    mut self,
    signer: Arc<dyn EdgeXTransportSigner + Send + Sync>,
  ) -> Self {
    self.transport_signer = Some(signer);
    self
  }

  /// Sets a clock offset in milliseconds (`server_ms - local_ms`) applied to automatic
  /// `X-edgeX-Timestamp` signing timestamps.
  #[must_use]
  #[inline]
  pub const fn with_clock_offset_ms(mut self, offset_ms: i64) -> Self {
    self.clock_offset_ms = offset_ms;
    self
  }

  /// Returns the validated multi-host edgeX [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns `true` if a default [`EdgeXTransportSigner`] is attached to this client.
  #[inline]
  pub const fn has_transport_signer(&self) -> bool {
    self.transport_signer.is_some()
  }

  /// Returns the configured signing clock offset in milliseconds.
  #[inline]
  pub const fn clock_offset_ms(&self) -> i64 {
    self.clock_offset_ms
  }

  /// Returns a shared reference to the backing transport.
  #[inline]
  pub const fn transport(&self) -> &T {
    &self.transport
  }

  /// Returns a mutable reference to the backing transport.
  #[inline]
  pub const fn transport_mut(&mut self) -> &mut T {
    &mut self.transport
  }

  /// Consumes this client and returns the backing transport.
  #[inline]
  pub fn into_transport(self) -> T {
    self.transport
  }

  #[cfg(feature = "serde")]
  #[inline]
  fn signing_timestamp(&self) -> TimestampMs {
    TimestampMs::new(
      current_timestamp_ms()
        .as_millis()
        .saturating_add(self.clock_offset_ms),
    )
  }
}

impl<T: SyncHttpTransport> SyncHttpClient<T> {
  /// Dispatches an already-encoded [`EncodedRequest`] with optional [`TransportAuthHeaders`]
  /// synchronously and returns the raw response.
  pub fn send_encoded(
    &self,
    request: &EncodedRequest,
    auth: Option<&TransportAuthHeaders>,
  ) -> Result<RawHttpResponse, HttpClientError<T::Error>> {
    let raw = build_raw_request(&self.endpoints, request, auth)?;
    self.transport.send(raw).map_err(HttpClientError::Transport)
  }

  /// Encodes, optionally HMAC-signs (using the configured transport signer), transmits, and
  /// decodes a typed [`HttpOperation`] using the default JSON codec, returning an
  /// [`http::Response`](Response) carrying the HTTP status, version, response headers, and decoded
  /// payload (`.into_body()`).
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub fn execute<Op: HttpOperation>(
    &self,
    operation: &Op,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    self.execute_with_codec(operation, &DefaultJsonCodec::default())
  }

  /// Encodes, optionally HMAC-signs (using the configured transport signer), transmits, and
  /// decodes a typed [`HttpOperation`] using a custom [`JsonCodec`], returning an
  /// [`http::Response`](Response) carrying the HTTP status, version, response headers, and decoded
  /// payload (`.into_body()`).
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub fn execute_with_codec<Op: HttpOperation, C: JsonCodec>(
    &self,
    operation: &Op,
    codec: &C,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    let encoded = operation.encode(codec)?;
    let auth = if encoded.requires_hmac() {
      let signer = self
        .transport_signer
        .as_deref()
        .ok_or(HttpClientError::MissingTransportSigner)?;
      let sign_req = encoded.to_transport_sign_request(self.signing_timestamp(), codec)?;
      Some(sign_transport_request(signer, &sign_req)?)
    } else {
      None
    };
    let response = self.send_encoded(&encoded, auth.as_ref())?;
    Ok(response.decode_with(|raw| operation.decode(raw.status_code(), raw.body(), codec))?)
  }

  /// Encodes, signs with an explicit `signer` and `timestamp` when required, transmits, and
  /// decodes a typed [`HttpOperation`] using the default JSON codec, returning an
  /// [`http::Response`](Response) carrying the HTTP status, version, response headers, and decoded
  /// payload (`.into_body()`).
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub fn execute_signed<Op: HttpOperation, S: EdgeXTransportSigner + ?Sized>(
    &self,
    operation: &Op,
    signer: &S,
    timestamp: TimestampMs,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    self.execute_signed_with_codec(operation, signer, timestamp, &DefaultJsonCodec::default())
  }

  /// Encodes, signs with an explicit `signer` and `timestamp` when required, transmits, and
  /// decodes a typed [`HttpOperation`] using a custom [`JsonCodec`], returning an
  /// [`http::Response`](Response) carrying the HTTP status, version, response headers, and decoded
  /// payload (`.into_body()`).
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub fn execute_signed_with_codec<
    Op: HttpOperation,
    S: EdgeXTransportSigner + ?Sized,
    C: JsonCodec,
  >(
    &self,
    operation: &Op,
    signer: &S,
    timestamp: TimestampMs,
    codec: &C,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    let encoded = operation.encode(codec)?;
    let auth = if encoded.requires_hmac() {
      let sign_req = encoded.to_transport_sign_request(timestamp, codec)?;
      Some(sign_transport_request(signer, &sign_req)?)
    } else {
      None
    };
    let response = self.send_encoded(&encoded, auth.as_ref())?;
    Ok(response.decode_with(|raw| operation.decode(raw.status_code(), raw.body(), codec))?)
  }
}

/// Asynchronous edgeX V2 HTTP client backed by any [`AsyncHttpTransport`].
#[derive(Clone)]
pub struct AsyncHttpClient<T> {
  endpoints: Endpoints,
  transport_signer: Option<Arc<dyn EdgeXTransportSigner + Send + Sync>>,
  clock_offset_ms: i64,
  transport: T,
}

impl<T: fmt::Debug> fmt::Debug for AsyncHttpClient<T> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_struct("AsyncHttpClient")
      .field("endpoints", &self.endpoints)
      .field("has_transport_signer", &self.transport_signer.is_some())
      .field("clock_offset_ms", &self.clock_offset_ms)
      .field("transport", &self.transport)
      .finish()
  }
}

impl<T> AsyncHttpClient<T> {
  /// Constructs an async client targeting validated `endpoints` using `transport`.
  #[inline]
  pub const fn new(endpoints: Endpoints, transport: T) -> Self {
    Self {
      endpoints,
      transport_signer: None,
      clock_offset_ms: 0,
      transport,
    }
  }

  /// Constructs an async client targeting the canonical URLs of `environment` using `transport`.
  #[inline]
  pub fn official(environment: Environment, transport: T) -> Self {
    Self::new(Endpoints::for_environment(environment), transport)
  }

  /// Validates `options` and constructs an async client using `transport`.
  #[inline]
  pub fn from_endpoint_options(
    options: &EndpointOptions,
    transport: T,
  ) -> Result<Self, EndpointConfigError> {
    Ok(Self::new(options.resolve()?, transport))
  }

  /// Attaches an [`EdgeXTransportSigner`] used automatically for private HMAC-authenticated
  /// operations executed through `execute` / `execute_with_codec`.
  #[must_use]
  #[inline]
  pub fn with_transport_signer<S>(mut self, signer: S) -> Self
  where
    S: EdgeXTransportSigner + Send + Sync + 'static,
  {
    self.transport_signer = Some(Arc::new(signer));
    self
  }

  /// Attaches a shared [`EdgeXTransportSigner`] trait object used automatically for private
  /// HMAC-authenticated operations.
  #[must_use]
  #[inline]
  pub fn with_shared_transport_signer(
    mut self,
    signer: Arc<dyn EdgeXTransportSigner + Send + Sync>,
  ) -> Self {
    self.transport_signer = Some(signer);
    self
  }

  /// Sets a clock offset in milliseconds (`server_ms - local_ms`) applied to automatic
  /// `X-edgeX-Timestamp` signing timestamps.
  #[must_use]
  #[inline]
  pub const fn with_clock_offset_ms(mut self, offset_ms: i64) -> Self {
    self.clock_offset_ms = offset_ms;
    self
  }

  /// Returns the validated multi-host edgeX [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns `true` if a default [`EdgeXTransportSigner`] is attached to this client.
  #[inline]
  pub const fn has_transport_signer(&self) -> bool {
    self.transport_signer.is_some()
  }

  /// Returns the configured signing clock offset in milliseconds.
  #[inline]
  pub const fn clock_offset_ms(&self) -> i64 {
    self.clock_offset_ms
  }

  /// Returns a shared reference to the backing transport.
  #[inline]
  pub const fn transport(&self) -> &T {
    &self.transport
  }

  /// Returns a mutable reference to the backing transport.
  #[inline]
  pub const fn transport_mut(&mut self) -> &mut T {
    &mut self.transport
  }

  /// Consumes this client and returns the backing transport.
  #[inline]
  pub fn into_transport(self) -> T {
    self.transport
  }

  #[cfg(feature = "serde")]
  #[inline]
  fn signing_timestamp(&self) -> TimestampMs {
    TimestampMs::new(
      current_timestamp_ms()
        .as_millis()
        .saturating_add(self.clock_offset_ms),
    )
  }
}

impl<T: AsyncHttpTransport> AsyncHttpClient<T> {
  /// Dispatches an already-encoded [`EncodedRequest`] with optional [`TransportAuthHeaders`]
  /// asynchronously and returns the raw response.
  pub async fn send_encoded(
    &self,
    request: &EncodedRequest,
    auth: Option<&TransportAuthHeaders>,
  ) -> Result<RawHttpResponse, HttpClientError<T::Error>> {
    let raw = build_raw_request(&self.endpoints, request, auth)?;
    self
      .transport
      .send(raw)
      .await
      .map_err(HttpClientError::Transport)
  }

  /// Encodes, optionally HMAC-signs (using the configured transport signer), transmits
  /// asynchronously, and decodes a typed [`HttpOperation`] using the default JSON codec, returning
  /// an [`http::Response`](Response) carrying the HTTP status, version, response headers, and
  /// decoded payload (`.into_body()`).
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub async fn execute<Op: HttpOperation>(
    &self,
    operation: &Op,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    self
      .execute_with_codec(operation, &DefaultJsonCodec::default())
      .await
  }

  /// Encodes, optionally HMAC-signs (using the configured transport signer), transmits
  /// asynchronously, and decodes a typed [`HttpOperation`] using a custom [`JsonCodec`], returning
  /// an [`http::Response`](Response) carrying the HTTP status, version, response headers, and
  /// decoded payload (`.into_body()`).
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub async fn execute_with_codec<Op: HttpOperation, C: JsonCodec>(
    &self,
    operation: &Op,
    codec: &C,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    let encoded = operation.encode(codec)?;
    let auth = if encoded.requires_hmac() {
      let signer = self
        .transport_signer
        .as_deref()
        .ok_or(HttpClientError::MissingTransportSigner)?;
      let sign_req = encoded.to_transport_sign_request(self.signing_timestamp(), codec)?;
      Some(sign_transport_request(signer, &sign_req)?)
    } else {
      None
    };
    let response = self.send_encoded(&encoded, auth.as_ref()).await?;
    Ok(response.decode_with(|raw| operation.decode(raw.status_code(), raw.body(), codec))?)
  }

  /// Encodes, signs with an explicit `signer` and `timestamp` when required, transmits
  /// asynchronously, and decodes a typed [`HttpOperation`] using the default JSON codec, returning
  /// an [`http::Response`](Response) carrying the HTTP status, version, response headers, and
  /// decoded payload (`.into_body()`).
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub async fn execute_signed<Op: HttpOperation, S: EdgeXTransportSigner + ?Sized>(
    &self,
    operation: &Op,
    signer: &S,
    timestamp: TimestampMs,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    self
      .execute_signed_with_codec(operation, signer, timestamp, &DefaultJsonCodec::default())
      .await
  }

  /// Encodes, signs with an explicit `signer` and `timestamp` when required, transmits
  /// asynchronously, and decodes a typed [`HttpOperation`] using a custom [`JsonCodec`], returning
  /// an [`http::Response`](Response) carrying the HTTP status, version, response headers, and
  /// decoded payload (`.into_body()`).
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub async fn execute_signed_with_codec<
    Op: HttpOperation,
    S: EdgeXTransportSigner + ?Sized,
    C: JsonCodec,
  >(
    &self,
    operation: &Op,
    signer: &S,
    timestamp: TimestampMs,
    codec: &C,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    let encoded = operation.encode(codec)?;
    let auth = if encoded.requires_hmac() {
      let sign_req = encoded.to_transport_sign_request(timestamp, codec)?;
      Some(sign_transport_request(signer, &sign_req)?)
    } else {
      None
    };
    let response = self.send_encoded(&encoded, auth.as_ref()).await?;
    Ok(response.decode_with(|raw| operation.decode(raw.status_code(), raw.body(), codec))?)
  }
}

/// Blocking edgeX V2 HTTP client backed by [`tidecurl_transport::UreqTransport`].
#[cfg(feature = "ureq")]
#[cfg_attr(docsrs, doc(cfg(all(feature = "std", feature = "ureq"))))]
pub type UreqHttpClient = SyncHttpClient<UreqTransport>;

#[cfg(feature = "ureq")]
impl UreqHttpClient {
  /// Creates a blocking `ureq` client targeting edgeX Mainnet with default transport settings.
  #[inline]
  pub fn mainnet() -> Self {
    Self::for_environment(Environment::Mainnet)
  }

  /// Creates a blocking `ureq` client targeting `environment` with default transport settings.
  #[inline]
  pub fn for_environment(environment: Environment) -> Self {
    Self::official(environment, UreqTransport::new())
  }

  /// Validates both `endpoints` and `http` options and constructs a configured `ureq` client.
  pub fn from_options(
    endpoints: &EndpointOptions,
    http: &HttpClientOptions,
  ) -> Result<Self, HttpClientError<core::convert::Infallible>> {
    let endpoints = endpoints.resolve()?;
    let transport = UreqTransport::from_options(http)?;
    Ok(Self::new(endpoints, transport))
  }
}

/// Asynchronous edgeX V2 HTTP client backed by [`tidecurl_transport::ReqwestTransport`].
#[cfg(feature = "reqwest")]
#[cfg_attr(docsrs, doc(cfg(all(feature = "std", feature = "reqwest"))))]
pub type ReqwestHttpClient = AsyncHttpClient<ReqwestTransport>;

#[cfg(feature = "reqwest")]
impl ReqwestHttpClient {
  /// Creates an async `reqwest` client targeting edgeX Mainnet with default transport settings.
  #[inline]
  pub fn mainnet() -> Self {
    Self::for_environment(Environment::Mainnet)
  }

  /// Creates an async `reqwest` client targeting `environment` with default transport settings.
  #[inline]
  pub fn for_environment(environment: Environment) -> Self {
    Self::official(environment, ReqwestTransport::new())
  }

  /// Validates both `endpoints` and `http` options and constructs a configured `reqwest` client.
  pub fn from_options(
    endpoints: &EndpointOptions,
    http: &HttpClientOptions,
  ) -> Result<Self, HttpClientError<core::convert::Infallible>> {
    let endpoints = endpoints.resolve()?;
    let transport = ReqwestTransport::from_options(http)?;
    Ok(Self::new(endpoints, transport))
  }
}
