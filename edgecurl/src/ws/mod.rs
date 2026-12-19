//! Synchronous and asynchronous Public (`/api/v1/public/ws`) and Private (`/api/v1/private/ws`)
//! WebSocket clients for edgeX built on [`tidecurl_transport`] and [`edgecurl_proto::ws`].

use core::time::Duration;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use edgecurl_proto::{
  DecodeError, DefaultJsonCodec, EdgeXTransportSigner, EndpointConfigError, EndpointOptions,
  Endpoints, Environment, JsonCodec, SigningError, TransportAuthHeaders, WsOutbound,
  WsPrivateEvent, WsPrivateSession, WsProtocolError, WsPublicEvent, WsPublicSession,
  WsSessionConfig, build_private_ws_sign_request,
  network::{API_KEY_HEADER, PASSPHRASE_HEADER, SIGNATURE_HEADER, TIMESTAMP_HEADER},
  sign_transport_request,
};
use edgecurl_types::{AccountId, TimestampMs, Utf8Bytes, ws::WsChannel};
use tidecurl_transport::{
  AsyncWsConnector, AsyncWsTransport, ResolvedWsConnectOptions, SyncWsConnector, SyncWsTransport,
  WsConnectOptions, WsFrame, WsOptionsError,
};
#[cfg(feature = "tokio-tungstenite")]
use tidecurl_transport::{TokioTungsteniteConnector, TokioTungsteniteTransport};
#[cfg(feature = "tungstenite")]
use tidecurl_transport::{TungsteniteConnector, TungsteniteTransport};
use vitrina::View;

/// Error returned by edgeX Public and Private WebSocket clients.
#[derive(Debug, thiserror::Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsClientError<E> {
  /// edgeX endpoint configuration validation failed.
  #[error("invalid edgeX endpoint configuration: {0}")]
  EndpointConfig(#[from] EndpointConfigError),

  /// WebSocket connection option validation failed.
  #[error("invalid WebSocket connection options: {0}")]
  Options(#[from] WsOptionsError),

  /// Signing the Private WebSocket HTTP Upgrade handshake failed.
  #[error("failed to sign edgeX WebSocket handshake: {0}")]
  Signing(#[from] SigningError),

  /// A protocol-layer encode, decode, server error, or session state error occurred.
  #[error("edgeX WebSocket protocol error: {0}")]
  Protocol(#[from] WsProtocolError),

  /// The backing WebSocket transport failed.
  #[error("WebSocket transport failed: {0}")]
  Transport(#[source] E),

  /// Heartbeat pong timeout elapsed and the session requested a transport reconnect.
  #[error("WebSocket heartbeat pong timeout; reconnect required")]
  ReconnectRequired,

  /// The WebSocket stream closed cleanly or reached EOF.
  #[error("WebSocket connection closed")]
  Closed,
}

/// Configuration bundle shared by edgeX Public and Private WebSocket clients.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WsClientOptions {
  endpoints: EndpointOptions,
  connect: WsConnectOptions,
  session: WsSessionConfig,
  clock_offset_ms: i64,
}

impl Default for WsClientOptions {
  #[inline]
  fn default() -> Self {
    Self::mainnet()
  }
}

impl WsClientOptions {
  /// Creates WebSocket client options targeting edgeX Mainnet.
  #[inline]
  pub fn mainnet() -> Self {
    Self::official(Environment::Mainnet)
  }

  /// Creates WebSocket client options targeting `environment`.
  #[inline]
  pub fn official(environment: Environment) -> Self {
    Self {
      endpoints: EndpointOptions::official(environment),
      connect: WsConnectOptions::new(environment.public_ws_url()),
      session: WsSessionConfig::default(),
      clock_offset_ms: 0,
    }
  }

  /// Replaces the edgeX multi-host endpoint options.
  #[must_use]
  #[inline]
  pub fn with_endpoints(mut self, endpoints: EndpointOptions) -> Self {
    self.endpoints = endpoints;
    self
  }

  /// Replaces the underlying [`WsConnectOptions`] (timeouts, extra headers, reconnect policy).
  ///
  /// The target URL (and `X-edgeX-*` handshake headers for Private WebSocket connections) are
  /// populated automatically during connection setup.
  #[must_use]
  #[inline]
  pub fn with_connect_options(mut self, connect: WsConnectOptions) -> Self {
    self.connect = connect;
    self
  }

  /// Replaces the Sans-I/O [`WsSessionConfig`].
  #[must_use]
  #[inline]
  pub const fn with_session_config(mut self, session: WsSessionConfig) -> Self {
    self.session = session;
    self
  }

  /// Sets a clock offset in milliseconds (`server_ms - local_ms`) applied to automatic Private
  /// WebSocket handshake signing timestamps.
  #[must_use]
  #[inline]
  pub const fn with_clock_offset_ms(mut self, offset_ms: i64) -> Self {
    self.clock_offset_ms = offset_ms;
    self
  }

  /// Returns the endpoint options.
  #[inline]
  pub const fn endpoints(&self) -> &EndpointOptions {
    &self.endpoints
  }

  /// Returns the base transport connection options.
  #[inline]
  pub const fn connect_options(&self) -> &WsConnectOptions {
    &self.connect
  }

  /// Returns the Sans-I/O session configuration.
  #[inline]
  pub const fn session_config(&self) -> WsSessionConfig {
    self.session
  }

  /// Returns the configured signing clock offset in milliseconds.
  #[inline]
  pub const fn clock_offset_ms(&self) -> i64 {
    self.clock_offset_ms
  }

  #[inline]
  fn signing_timestamp(&self) -> TimestampMs {
    let millis = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .map_or(0, |elapsed| {
        i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
      });
    TimestampMs::new(millis.saturating_add(self.clock_offset_ms))
  }
}

/// Builds validated [`ResolvedWsConnectOptions`] for edgeX's Public WebSocket (`/api/v1/public/ws`).
pub fn build_public_connect_options(
  endpoints: &Endpoints,
  base: &WsConnectOptions,
) -> Result<ResolvedWsConnectOptions, WsOptionsError> {
  base.clone().with_url(endpoints.public_ws_url()).resolve()
}

/// Builds validated [`ResolvedWsConnectOptions`] for edgeX's authenticated Private WebSocket
/// (`/api/v1/private/ws?accountId=<id>&timestamp=<ms>`).
///
/// Marks `X-edgeX-Api-Key`, `X-edgeX-Passphrase`, and `X-edgeX-Signature` as sensitive so they
/// are redacted in `Debug` output.
pub fn build_private_connect_options(
  endpoints: &Endpoints,
  account_id: AccountId,
  timestamp: TimestampMs,
  auth: &TransportAuthHeaders,
  base: &WsConnectOptions,
) -> Result<ResolvedWsConnectOptions, WsOptionsError> {
  let url = endpoints.private_ws_connect_url(account_id, timestamp);
  base
    .clone()
    .with_url(url.as_str())
    .try_with_sensitive_header(API_KEY_HEADER, auth.api_key())?
    .try_with_sensitive_header(PASSPHRASE_HEADER, auth.passphrase())?
    .try_with_header(TIMESTAMP_HEADER, auth.timestamp())?
    .try_with_sensitive_header(SIGNATURE_HEADER, auth.signature())?
    .resolve()
}

#[inline]
fn elapsed_ms(started_at: Instant) -> u64 {
  u64::try_from(started_at.elapsed().as_millis()).unwrap_or(u64::MAX)
}

#[inline]
fn heartbeat_poll_delay(config: WsSessionConfig) -> Option<Duration> {
  let hb = config.heartbeat();
  let ping_ms = hb.ping_interval_ms();
  if ping_ms == 0 {
    return None;
  }
  let pong_ms = hb.pong_timeout_ms();
  let delay_ms = if pong_ms > 0 {
    ping_ms.min(pong_ms)
  } else {
    ping_ms
  };
  Some(Duration::from_millis(delay_ms))
}

fn text_from_bytes(bytes: Vec<u8>) -> Result<String, WsProtocolError> {
  String::from_utf8(bytes).map_err(|_| {
    WsProtocolError::Decode(DecodeError::InvalidUtf8(Utf8Bytes::from_static(
      "non-UTF-8 WebSocket binary frame",
    )))
  })
}

// ── Public WebSocket Clients (/api/v1/public/ws) ─────────────────────────────

/// Synchronous edgeX Public WebSocket client driving [`WsPublicSession`] over any
/// [`SyncWsTransport`].
#[derive(Debug)]
pub struct SyncWsPublicClient<T> {
  endpoints: Endpoints,
  session: WsPublicSession,
  transport: T,
  started_at: Instant,
}

impl<T> SyncWsPublicClient<T> {
  /// Returns the resolved multi-host edgeX [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns a shared reference to the underlying Sans-I/O [`WsPublicSession`].
  #[inline]
  pub const fn session(&self) -> &WsPublicSession {
    &self.session
  }

  /// Returns a mutable reference to the underlying Sans-I/O [`WsPublicSession`].
  #[inline]
  pub const fn session_mut(&mut self) -> &mut WsPublicSession {
    &mut self.session
  }

  /// Returns a shared reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport(&self) -> &T {
    &self.transport
  }

  /// Returns a mutable reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport_mut(&mut self) -> &mut T {
    &mut self.transport
  }

  /// Consumes this client and returns the backing WebSocket transport.
  #[inline]
  pub fn into_transport(self) -> T {
    self.transport
  }

  /// Returns the maximum polling interval needed to drive configured heartbeat timers, or `None`
  /// when idle pings are disabled (`ping_interval_ms == 0`).
  #[inline]
  pub fn next_timeout_delay(&self) -> Option<Duration> {
    heartbeat_poll_delay(self.session.config())
  }
}

impl<T: SyncWsTransport> SyncWsPublicClient<T> {
  /// Connects synchronously to edgeX's Public WebSocket (`/api/v1/public/ws`) using `connector`
  /// and `options`.
  pub fn connect<C>(
    connector: &C,
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<T::Error>>
  where
    C: SyncWsConnector<Transport = T>,
  {
    let endpoints = options.endpoints.resolve()?;
    let resolved = build_public_connect_options(&endpoints, &options.connect)?;
    let transport = connector
      .connect(&resolved)
      .map_err(WsClientError::Transport)?;
    let started_at = Instant::now();
    let mut session = WsPublicSession::new(options.session);
    session.on_connected(0, &DefaultJsonCodec::default())?;
    let mut client = Self {
      endpoints,
      session,
      transport,
      started_at,
    };
    client.flush_outbound()?;
    Ok(client)
  }

  /// Flushes all queued outbound actions from [`WsPublicSession`] through the transport.
  ///
  /// Returns `Err(WsClientError::ReconnectRequired)` if the session emitted
  /// [`WsOutbound::Reconnect`] after a heartbeat pong timeout.
  pub fn flush_outbound(&mut self) -> Result<usize, WsClientError<T::Error>> {
    let mut sent = 0;
    while let Some(action) = self.session.poll_outbound() {
      match action {
        WsOutbound::SendText(text) => {
          self
            .transport
            .send_frame(WsFrame::Text(text.as_str().to_owned()))
            .map_err(WsClientError::Transport)?;
          sent += 1;
        }
        WsOutbound::SendPong(payload) => {
          self
            .transport
            .send_frame(WsFrame::Pong(payload))
            .map_err(WsClientError::Transport)?;
          sent += 1;
        }
        WsOutbound::Reconnect => {
          self.session.on_disconnected();
          return Err(WsClientError::ReconnectRequired);
        }
        _ => {}
      }
    }
    Ok(sent)
  }

  /// Advances heartbeat timers to the current monotonic clock and flushes any scheduled client
  /// ping frame.
  pub fn tick_timeout(&mut self) -> Result<usize, WsClientError<T::Error>> {
    self.session.on_tick(elapsed_ms(self.started_at));
    self.flush_outbound()
  }

  /// Subscribes to a typed public [`WsChannel`] and flushes its `subscribe` frame immediately.
  pub fn subscribe_channel(&mut self, channel: WsChannel) -> Result<bool, WsClientError<T::Error>> {
    let added = self
      .session
      .subscribe_channel(channel, &DefaultJsonCodec::default())?;
    self.flush_outbound()?;
    Ok(added)
  }

  /// Subscribes to a raw channel topic name and flushes its `subscribe` frame immediately.
  pub fn subscribe_raw(
    &mut self,
    channel: impl Into<Utf8Bytes>,
  ) -> Result<bool, WsClientError<T::Error>> {
    let added = self
      .session
      .subscribe_raw(channel, &DefaultJsonCodec::default())?;
    self.flush_outbound()?;
    Ok(added)
  }

  /// Unsubscribes from a typed public [`WsChannel`] and flushes its `unsubscribe` frame.
  pub fn unsubscribe_channel(
    &mut self,
    channel: WsChannel,
  ) -> Result<bool, WsClientError<T::Error>> {
    let removed = self
      .session
      .unsubscribe_channel(channel, &DefaultJsonCodec::default())?;
    self.flush_outbound()?;
    Ok(removed)
  }

  /// Unsubscribes from a raw channel topic name and flushes its `unsubscribe` frame.
  pub fn unsubscribe_raw(&mut self, channel: &str) -> Result<bool, WsClientError<T::Error>> {
    let removed = self
      .session
      .unsubscribe_raw(channel, &DefaultJsonCodec::default())?;
    self.flush_outbound()?;
    Ok(removed)
  }

  /// Advances heartbeat timers, flushes outbound frames, and waits up to `read_timeout` for the
  /// next [`WsPublicEvent`] using the default JSON codec.
  pub fn next_event(
    &mut self,
    read_timeout: Option<Duration>,
  ) -> Result<Option<WsPublicEvent>, WsClientError<T::Error>> {
    self.next_event_with_codec(read_timeout, &DefaultJsonCodec::default())
  }

  /// Advances heartbeat timers, flushes outbound frames, and waits up to `read_timeout` for the
  /// next [`WsPublicEvent`] using a custom [`JsonCodec`].
  pub fn next_event_with_codec<C: JsonCodec>(
    &mut self,
    read_timeout: Option<Duration>,
    codec: &C,
  ) -> Result<Option<WsPublicEvent>, WsClientError<T::Error>> {
    loop {
      if let Some(ev) = self.session.poll_event() {
        return Ok(Some(ev));
      }
      self.tick_timeout()?;

      let effective_timeout = match (read_timeout, self.next_timeout_delay()) {
        (Some(user), Some(session)) => Some(user.min(session)),
        (Some(user), None) => Some(user),
        (None, Some(session)) => Some(session),
        (None, None) => None,
      };

      match self
        .transport
        .read_frame(effective_timeout)
        .map_err(WsClientError::Transport)?
      {
        Some(WsFrame::Text(text)) => {
          self
            .session
            .on_text_frame(elapsed_ms(self.started_at), &text, codec)?;
          self.flush_outbound()?;
        }
        Some(WsFrame::Binary(bytes)) => {
          let text = text_from_bytes(bytes)?;
          self
            .session
            .on_text_frame(elapsed_ms(self.started_at), &text, codec)?;
          self.flush_outbound()?;
        }
        Some(WsFrame::Ping(payload)) => {
          self.session.on_ping(elapsed_ms(self.started_at), &payload);
          self.flush_outbound()?;
        }
        Some(WsFrame::Pong(_)) => {
          self.session.on_pong(elapsed_ms(self.started_at));
        }
        Some(WsFrame::Close) => {
          self.session.on_disconnected();
          return Err(WsClientError::Closed);
        }
        None => {
          self.tick_timeout()?;
          return Ok(self.session.poll_event());
        }
      }
    }
  }

  /// Marks the session disconnected and initiates a clean WebSocket close handshake.
  pub fn close(&mut self) -> Result<(), WsClientError<T::Error>> {
    self.session.on_disconnected();
    self.transport.close().map_err(WsClientError::Transport)
  }
}

/// Asynchronous edgeX Public WebSocket client driving [`WsPublicSession`] over any
/// [`AsyncWsTransport`].
#[derive(Debug)]
pub struct AsyncWsPublicClient<T> {
  endpoints: Endpoints,
  session: WsPublicSession,
  transport: T,
  started_at: Instant,
}

impl<T> AsyncWsPublicClient<T> {
  /// Returns the resolved multi-host edgeX [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns a shared reference to the underlying Sans-I/O [`WsPublicSession`].
  #[inline]
  pub const fn session(&self) -> &WsPublicSession {
    &self.session
  }

  /// Returns a mutable reference to the underlying Sans-I/O [`WsPublicSession`].
  #[inline]
  pub const fn session_mut(&mut self) -> &mut WsPublicSession {
    &mut self.session
  }

  /// Returns a shared reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport(&self) -> &T {
    &self.transport
  }

  /// Returns a mutable reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport_mut(&mut self) -> &mut T {
    &mut self.transport
  }

  /// Consumes this client and returns the backing WebSocket transport.
  #[inline]
  pub fn into_transport(self) -> T {
    self.transport
  }

  /// Returns the maximum polling interval needed to drive configured heartbeat timers, or `None`
  /// when idle pings are disabled (`ping_interval_ms == 0`).
  #[inline]
  pub fn next_timeout_delay(&self) -> Option<Duration> {
    heartbeat_poll_delay(self.session.config())
  }
}

impl<T: AsyncWsTransport> AsyncWsPublicClient<T> {
  /// Connects asynchronously to edgeX's Public WebSocket (`/api/v1/public/ws`) using `connector`
  /// and `options`.
  pub async fn connect<C>(
    connector: &C,
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<T::Error>>
  where
    C: AsyncWsConnector<Transport = T>,
  {
    let endpoints = options.endpoints.resolve()?;
    let resolved = build_public_connect_options(&endpoints, &options.connect)?;
    let transport = connector
      .connect(&resolved)
      .await
      .map_err(WsClientError::Transport)?;
    let started_at = Instant::now();
    let mut session = WsPublicSession::new(options.session);
    session.on_connected(0, &DefaultJsonCodec::default())?;
    let mut client = Self {
      endpoints,
      session,
      transport,
      started_at,
    };
    client.flush_outbound().await?;
    Ok(client)
  }

  /// Flushes all queued outbound actions from [`WsPublicSession`] asynchronously.
  ///
  /// Returns `Err(WsClientError::ReconnectRequired)` if the session emitted
  /// [`WsOutbound::Reconnect`] after a heartbeat pong timeout.
  pub async fn flush_outbound(&mut self) -> Result<usize, WsClientError<T::Error>> {
    let mut sent = 0;
    while let Some(action) = self.session.poll_outbound() {
      match action {
        WsOutbound::SendText(text) => {
          self
            .transport
            .send_frame(WsFrame::Text(text.as_str().to_owned()))
            .await
            .map_err(WsClientError::Transport)?;
          sent += 1;
        }
        WsOutbound::SendPong(payload) => {
          self
            .transport
            .send_frame(WsFrame::Pong(payload))
            .await
            .map_err(WsClientError::Transport)?;
          sent += 1;
        }
        WsOutbound::Reconnect => {
          self.session.on_disconnected();
          return Err(WsClientError::ReconnectRequired);
        }
        _ => {}
      }
    }
    Ok(sent)
  }

  /// Advances heartbeat timers to the current monotonic clock and flushes any scheduled client
  /// ping frame asynchronously.
  pub async fn tick_timeout(&mut self) -> Result<usize, WsClientError<T::Error>> {
    self.session.on_tick(elapsed_ms(self.started_at));
    self.flush_outbound().await
  }

  /// Subscribes to a typed public [`WsChannel`] and flushes its `subscribe` frame asynchronously.
  pub async fn subscribe_channel(
    &mut self,
    channel: WsChannel,
  ) -> Result<bool, WsClientError<T::Error>> {
    let added = self
      .session
      .subscribe_channel(channel, &DefaultJsonCodec::default())?;
    self.flush_outbound().await?;
    Ok(added)
  }

  /// Subscribes to a raw channel topic name and flushes its `subscribe` frame asynchronously.
  pub async fn subscribe_raw(
    &mut self,
    channel: impl Into<Utf8Bytes>,
  ) -> Result<bool, WsClientError<T::Error>> {
    let added = self
      .session
      .subscribe_raw(channel, &DefaultJsonCodec::default())?;
    self.flush_outbound().await?;
    Ok(added)
  }

  /// Unsubscribes from a typed public [`WsChannel`] and flushes its `unsubscribe` frame
  /// asynchronously.
  pub async fn unsubscribe_channel(
    &mut self,
    channel: WsChannel,
  ) -> Result<bool, WsClientError<T::Error>> {
    let removed = self
      .session
      .unsubscribe_channel(channel, &DefaultJsonCodec::default())?;
    self.flush_outbound().await?;
    Ok(removed)
  }

  /// Unsubscribes from a raw channel topic name and flushes its `unsubscribe` frame
  /// asynchronously.
  pub async fn unsubscribe_raw(&mut self, channel: &str) -> Result<bool, WsClientError<T::Error>> {
    let removed = self
      .session
      .unsubscribe_raw(channel, &DefaultJsonCodec::default())?;
    self.flush_outbound().await?;
    Ok(removed)
  }

  /// Awaits the next [`WsPublicEvent`], automatically replying to RFC 6455 and application Ping
  /// frames, using the default JSON codec.
  pub async fn next_event(&mut self) -> Result<WsPublicEvent, WsClientError<T::Error>> {
    self
      .next_event_with_codec(&DefaultJsonCodec::default())
      .await
  }

  /// Awaits the next [`WsPublicEvent`], automatically replying to RFC 6455 and application Ping
  /// frames, using a custom [`JsonCodec`].
  pub async fn next_event_with_codec<C: JsonCodec>(
    &mut self,
    codec: &C,
  ) -> Result<WsPublicEvent, WsClientError<T::Error>> {
    loop {
      if let Some(ev) = self.session.poll_event() {
        return Ok(ev);
      }
      self.tick_timeout().await?;

      match self
        .transport
        .read_frame()
        .await
        .map_err(WsClientError::Transport)?
      {
        Some(WsFrame::Text(text)) => {
          self
            .session
            .on_text_frame(elapsed_ms(self.started_at), &text, codec)?;
          self.flush_outbound().await?;
        }
        Some(WsFrame::Binary(bytes)) => {
          let text = text_from_bytes(bytes)?;
          self
            .session
            .on_text_frame(elapsed_ms(self.started_at), &text, codec)?;
          self.flush_outbound().await?;
        }
        Some(WsFrame::Ping(payload)) => {
          self.session.on_ping(elapsed_ms(self.started_at), &payload);
          self.flush_outbound().await?;
        }
        Some(WsFrame::Pong(_)) => {
          self.session.on_pong(elapsed_ms(self.started_at));
        }
        Some(WsFrame::Close) | None => {
          self.session.on_disconnected();
          return Err(WsClientError::Closed);
        }
      }
    }
  }

  /// Marks the session disconnected and initiates a clean WebSocket close handshake asynchronously.
  pub async fn close(&mut self) -> Result<(), WsClientError<T::Error>> {
    self.session.on_disconnected();
    self
      .transport
      .close()
      .await
      .map_err(WsClientError::Transport)
  }
}

// ── Private WebSocket Clients (/api/v1/private/ws) ───────────────────────────

/// Synchronous authenticated edgeX Private WebSocket client driving [`WsPrivateSession`] over
/// any [`SyncWsTransport`].
#[derive(Debug)]
pub struct SyncWsPrivateClient<T> {
  endpoints: Endpoints,
  session: WsPrivateSession,
  transport: T,
  started_at: Instant,
}

impl<T> SyncWsPrivateClient<T> {
  /// Returns the resolved multi-host edgeX [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns a shared reference to the underlying Sans-I/O [`WsPrivateSession`].
  #[inline]
  pub const fn session(&self) -> &WsPrivateSession {
    &self.session
  }

  /// Returns a mutable reference to the underlying Sans-I/O [`WsPrivateSession`].
  #[inline]
  pub const fn session_mut(&mut self) -> &mut WsPrivateSession {
    &mut self.session
  }

  /// Returns a shared reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport(&self) -> &T {
    &self.transport
  }

  /// Returns a mutable reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport_mut(&mut self) -> &mut T {
    &mut self.transport
  }

  /// Consumes this client and returns the backing WebSocket transport.
  #[inline]
  pub fn into_transport(self) -> T {
    self.transport
  }

  /// Returns the maximum polling interval needed to drive configured heartbeat timers, or `None`
  /// when idle pings are disabled (`ping_interval_ms == 0`).
  #[inline]
  pub fn next_timeout_delay(&self) -> Option<Duration> {
    heartbeat_poll_delay(self.session.config())
  }
}

impl<T: SyncWsTransport> SyncWsPrivateClient<T> {
  /// Connects synchronously to edgeX's authenticated Private WebSocket (`/api/v1/private/ws`)
  /// using the current wall-clock timestamp (adjusted by `options.clock_offset_ms()`).
  pub fn connect<C, S>(
    connector: &C,
    account_id: AccountId,
    signer: &S,
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<T::Error>>
  where
    C: SyncWsConnector<Transport = T>,
    S: EdgeXTransportSigner + ?Sized,
  {
    Self::connect_at(
      connector,
      account_id,
      signer,
      options.signing_timestamp(),
      options,
    )
  }

  /// Connects synchronously to edgeX's authenticated Private WebSocket (`/api/v1/private/ws`)
  /// signing the HTTP Upgrade handshake at an explicit `timestamp`.
  pub fn connect_at<C, S>(
    connector: &C,
    account_id: AccountId,
    signer: &S,
    timestamp: TimestampMs,
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<T::Error>>
  where
    C: SyncWsConnector<Transport = T>,
    S: EdgeXTransportSigner + ?Sized,
  {
    let endpoints = options.endpoints.resolve()?;
    let sign_req = build_private_ws_sign_request(account_id, timestamp);
    let auth = sign_transport_request(signer, &sign_req)?;
    let resolved =
      build_private_connect_options(&endpoints, account_id, timestamp, &auth, &options.connect)?;
    let transport = connector
      .connect(&resolved)
      .map_err(WsClientError::Transport)?;
    let started_at = Instant::now();
    let mut session = WsPrivateSession::new(options.session);
    session.on_connected(0);
    let mut client = Self {
      endpoints,
      session,
      transport,
      started_at,
    };
    client.flush_outbound()?;
    Ok(client)
  }

  /// Flushes all queued outbound actions from [`WsPrivateSession`] through the transport.
  ///
  /// Returns `Err(WsClientError::ReconnectRequired)` if the session emitted
  /// [`WsOutbound::Reconnect`] after a heartbeat pong timeout.
  pub fn flush_outbound(&mut self) -> Result<usize, WsClientError<T::Error>> {
    let mut sent = 0;
    while let Some(action) = self.session.poll_outbound() {
      match action {
        WsOutbound::SendText(text) => {
          self
            .transport
            .send_frame(WsFrame::Text(text.as_str().to_owned()))
            .map_err(WsClientError::Transport)?;
          sent += 1;
        }
        WsOutbound::SendPong(payload) => {
          self
            .transport
            .send_frame(WsFrame::Pong(payload))
            .map_err(WsClientError::Transport)?;
          sent += 1;
        }
        WsOutbound::Reconnect => {
          self.session.on_disconnected();
          return Err(WsClientError::ReconnectRequired);
        }
        _ => {}
      }
    }
    Ok(sent)
  }

  /// Advances heartbeat timers to the current monotonic clock and flushes any scheduled client
  /// ping frame.
  pub fn tick_timeout(&mut self) -> Result<usize, WsClientError<T::Error>> {
    self.session.on_tick(elapsed_ms(self.started_at));
    self.flush_outbound()
  }

  /// Advances heartbeat timers, flushes outbound frames, and waits up to `read_timeout` for the
  /// next [`WsPrivateEvent`] using the default JSON codec.
  pub fn next_event(
    &mut self,
    read_timeout: Option<Duration>,
  ) -> Result<Option<WsPrivateEvent>, WsClientError<T::Error>> {
    self.next_event_with_codec(read_timeout, &DefaultJsonCodec::default())
  }

  /// Advances heartbeat timers, flushes outbound frames, and waits up to `read_timeout` for the
  /// next [`WsPrivateEvent`] using a custom [`JsonCodec`].
  pub fn next_event_with_codec<C: JsonCodec>(
    &mut self,
    read_timeout: Option<Duration>,
    codec: &C,
  ) -> Result<Option<WsPrivateEvent>, WsClientError<T::Error>> {
    loop {
      if let Some(ev) = self.session.poll_event() {
        return Ok(Some(ev));
      }
      self.tick_timeout()?;

      let effective_timeout = match (read_timeout, self.next_timeout_delay()) {
        (Some(user), Some(session)) => Some(user.min(session)),
        (Some(user), None) => Some(user),
        (None, Some(session)) => Some(session),
        (None, None) => None,
      };

      match self
        .transport
        .read_frame(effective_timeout)
        .map_err(WsClientError::Transport)?
      {
        Some(WsFrame::Text(text)) => {
          self
            .session
            .on_text_frame(elapsed_ms(self.started_at), &text, codec)?;
          self.flush_outbound()?;
        }
        Some(WsFrame::Binary(bytes)) => {
          let text = text_from_bytes(bytes)?;
          self
            .session
            .on_text_frame(elapsed_ms(self.started_at), &text, codec)?;
          self.flush_outbound()?;
        }
        Some(WsFrame::Ping(payload)) => {
          self.session.on_ping(elapsed_ms(self.started_at), &payload);
          self.flush_outbound()?;
        }
        Some(WsFrame::Pong(_)) => {
          self.session.on_pong(elapsed_ms(self.started_at));
        }
        Some(WsFrame::Close) => {
          self.session.on_disconnected();
          return Err(WsClientError::Closed);
        }
        None => {
          self.tick_timeout()?;
          return Ok(self.session.poll_event());
        }
      }
    }
  }

  /// Marks the session disconnected and initiates a clean WebSocket close handshake.
  pub fn close(&mut self) -> Result<(), WsClientError<T::Error>> {
    self.session.on_disconnected();
    self.transport.close().map_err(WsClientError::Transport)
  }
}

/// Asynchronous authenticated edgeX Private WebSocket client driving [`WsPrivateSession`] over
/// any [`AsyncWsTransport`].
#[derive(Debug)]
pub struct AsyncWsPrivateClient<T> {
  endpoints: Endpoints,
  session: WsPrivateSession,
  transport: T,
  started_at: Instant,
}

impl<T> AsyncWsPrivateClient<T> {
  /// Returns the resolved multi-host edgeX [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns a shared reference to the underlying Sans-I/O [`WsPrivateSession`].
  #[inline]
  pub const fn session(&self) -> &WsPrivateSession {
    &self.session
  }

  /// Returns a mutable reference to the underlying Sans-I/O [`WsPrivateSession`].
  #[inline]
  pub const fn session_mut(&mut self) -> &mut WsPrivateSession {
    &mut self.session
  }

  /// Returns a shared reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport(&self) -> &T {
    &self.transport
  }

  /// Returns a mutable reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport_mut(&mut self) -> &mut T {
    &mut self.transport
  }

  /// Consumes this client and returns the backing WebSocket transport.
  #[inline]
  pub fn into_transport(self) -> T {
    self.transport
  }

  /// Returns the maximum polling interval needed to drive configured heartbeat timers, or `None`
  /// when idle pings are disabled (`ping_interval_ms == 0`).
  #[inline]
  pub fn next_timeout_delay(&self) -> Option<Duration> {
    heartbeat_poll_delay(self.session.config())
  }
}

impl<T: AsyncWsTransport> AsyncWsPrivateClient<T> {
  /// Connects asynchronously to edgeX's authenticated Private WebSocket (`/api/v1/private/ws`)
  /// using the current wall-clock timestamp (adjusted by `options.clock_offset_ms()`).
  pub async fn connect<C, S>(
    connector: &C,
    account_id: AccountId,
    signer: &S,
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<T::Error>>
  where
    C: AsyncWsConnector<Transport = T>,
    S: EdgeXTransportSigner + ?Sized,
  {
    Self::connect_at(
      connector,
      account_id,
      signer,
      options.signing_timestamp(),
      options,
    )
    .await
  }

  /// Connects asynchronously to edgeX's authenticated Private WebSocket (`/api/v1/private/ws`)
  /// signing the HTTP Upgrade handshake at an explicit `timestamp`.
  pub async fn connect_at<C, S>(
    connector: &C,
    account_id: AccountId,
    signer: &S,
    timestamp: TimestampMs,
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<T::Error>>
  where
    C: AsyncWsConnector<Transport = T>,
    S: EdgeXTransportSigner + ?Sized,
  {
    let endpoints = options.endpoints.resolve()?;
    let sign_req = build_private_ws_sign_request(account_id, timestamp);
    let auth = sign_transport_request(signer, &sign_req)?;
    let resolved =
      build_private_connect_options(&endpoints, account_id, timestamp, &auth, &options.connect)?;
    let transport = connector
      .connect(&resolved)
      .await
      .map_err(WsClientError::Transport)?;
    let started_at = Instant::now();
    let mut session = WsPrivateSession::new(options.session);
    session.on_connected(0);
    let mut client = Self {
      endpoints,
      session,
      transport,
      started_at,
    };
    client.flush_outbound().await?;
    Ok(client)
  }

  /// Flushes all queued outbound actions from [`WsPrivateSession`] asynchronously.
  ///
  /// Returns `Err(WsClientError::ReconnectRequired)` if the session emitted
  /// [`WsOutbound::Reconnect`] after a heartbeat pong timeout.
  pub async fn flush_outbound(&mut self) -> Result<usize, WsClientError<T::Error>> {
    let mut sent = 0;
    while let Some(action) = self.session.poll_outbound() {
      match action {
        WsOutbound::SendText(text) => {
          self
            .transport
            .send_frame(WsFrame::Text(text.as_str().to_owned()))
            .await
            .map_err(WsClientError::Transport)?;
          sent += 1;
        }
        WsOutbound::SendPong(payload) => {
          self
            .transport
            .send_frame(WsFrame::Pong(payload))
            .await
            .map_err(WsClientError::Transport)?;
          sent += 1;
        }
        WsOutbound::Reconnect => {
          self.session.on_disconnected();
          return Err(WsClientError::ReconnectRequired);
        }
        _ => {}
      }
    }
    Ok(sent)
  }

  /// Advances heartbeat timers to the current monotonic clock and flushes any scheduled client
  /// ping frame asynchronously.
  pub async fn tick_timeout(&mut self) -> Result<usize, WsClientError<T::Error>> {
    self.session.on_tick(elapsed_ms(self.started_at));
    self.flush_outbound().await
  }

  /// Awaits the next [`WsPrivateEvent`], automatically replying to RFC 6455 and application Ping
  /// frames, using the default JSON codec.
  pub async fn next_event(&mut self) -> Result<WsPrivateEvent, WsClientError<T::Error>> {
    self
      .next_event_with_codec(&DefaultJsonCodec::default())
      .await
  }

  /// Awaits the next [`WsPrivateEvent`], automatically replying to RFC 6455 and application Ping
  /// frames, using a custom [`JsonCodec`].
  pub async fn next_event_with_codec<C: JsonCodec>(
    &mut self,
    codec: &C,
  ) -> Result<WsPrivateEvent, WsClientError<T::Error>> {
    loop {
      if let Some(ev) = self.session.poll_event() {
        return Ok(ev);
      }
      self.tick_timeout().await?;

      match self
        .transport
        .read_frame()
        .await
        .map_err(WsClientError::Transport)?
      {
        Some(WsFrame::Text(text)) => {
          self
            .session
            .on_text_frame(elapsed_ms(self.started_at), &text, codec)?;
          self.flush_outbound().await?;
        }
        Some(WsFrame::Binary(bytes)) => {
          let text = text_from_bytes(bytes)?;
          self
            .session
            .on_text_frame(elapsed_ms(self.started_at), &text, codec)?;
          self.flush_outbound().await?;
        }
        Some(WsFrame::Ping(payload)) => {
          self.session.on_ping(elapsed_ms(self.started_at), &payload);
          self.flush_outbound().await?;
        }
        Some(WsFrame::Pong(_)) => {
          self.session.on_pong(elapsed_ms(self.started_at));
        }
        Some(WsFrame::Close) | None => {
          self.session.on_disconnected();
          return Err(WsClientError::Closed);
        }
      }
    }
  }

  /// Marks the session disconnected and initiates a clean WebSocket close handshake asynchronously.
  pub async fn close(&mut self) -> Result<(), WsClientError<T::Error>> {
    self.session.on_disconnected();
    self
      .transport
      .close()
      .await
      .map_err(WsClientError::Transport)
  }
}

// ── Concrete Tungstenite & Tokio-Tungstenite Aliases ─────────────────────────

/// Blocking edgeX Public WebSocket client backed by [`tidecurl_transport::TungsteniteTransport`].
#[cfg(feature = "tungstenite")]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "std", feature = "tungstenite", feature = "serde")))
)]
pub type TungsteniteWsPublicClient = SyncWsPublicClient<TungsteniteTransport>;

#[cfg(feature = "tungstenite")]
impl TungsteniteWsPublicClient {
  /// Connects synchronously to edgeX Public WebSocket (`/api/v1/public/ws`) using `tungstenite`
  /// and the shared default `rustls` configuration.
  pub fn connect_default(
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<<TungsteniteTransport as SyncWsTransport>::Error>> {
    let connector = TungsteniteConnector::new();
    Self::connect(&connector, options)
  }
}

/// Asynchronous edgeX Public WebSocket client backed by
/// [`tidecurl_transport::TokioTungsteniteTransport`].
#[cfg(feature = "tokio-tungstenite")]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "std", feature = "tokio-tungstenite", feature = "serde")))
)]
pub type TokioTungsteniteWsPublicClient = AsyncWsPublicClient<TokioTungsteniteTransport>;

#[cfg(feature = "tokio-tungstenite")]
impl TokioTungsteniteWsPublicClient {
  /// Connects asynchronously to edgeX Public WebSocket (`/api/v1/public/ws`) using
  /// `tokio-tungstenite` and the shared default `rustls` configuration.
  pub async fn connect_default(
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<<TokioTungsteniteTransport as AsyncWsTransport>::Error>> {
    let connector = TokioTungsteniteConnector::new();
    Self::connect(&connector, options).await
  }
}

/// Blocking authenticated edgeX Private WebSocket client backed by
/// [`tidecurl_transport::TungsteniteTransport`].
#[cfg(feature = "tungstenite")]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "std", feature = "tungstenite", feature = "serde")))
)]
pub type TungsteniteWsPrivateClient = SyncWsPrivateClient<TungsteniteTransport>;

#[cfg(feature = "tungstenite")]
impl TungsteniteWsPrivateClient {
  /// Connects synchronously to edgeX Private WebSocket (`/api/v1/private/ws`) using `tungstenite`
  /// and the shared default `rustls` configuration.
  pub fn connect_default<S: EdgeXTransportSigner + ?Sized>(
    account_id: AccountId,
    signer: &S,
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<<TungsteniteTransport as SyncWsTransport>::Error>> {
    let connector = TungsteniteConnector::new();
    Self::connect(&connector, account_id, signer, options)
  }
}

/// Asynchronous authenticated edgeX Private WebSocket client backed by
/// [`tidecurl_transport::TokioTungsteniteTransport`].
#[cfg(feature = "tokio-tungstenite")]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "std", feature = "tokio-tungstenite", feature = "serde")))
)]
pub type TokioTungsteniteWsPrivateClient = AsyncWsPrivateClient<TokioTungsteniteTransport>;

#[cfg(feature = "tokio-tungstenite")]
impl TokioTungsteniteWsPrivateClient {
  /// Connects asynchronously to edgeX Private WebSocket (`/api/v1/private/ws`) using
  /// `tokio-tungstenite` and the shared default `rustls` configuration.
  pub async fn connect_default<S: EdgeXTransportSigner + ?Sized>(
    account_id: AccountId,
    signer: &S,
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<<TokioTungsteniteTransport as AsyncWsTransport>::Error>> {
    let connector = TokioTungsteniteConnector::new();
    Self::connect(&connector, account_id, signer, options).await
  }
}
