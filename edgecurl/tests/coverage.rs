#![cfg(all(feature = "std", feature = "transport", feature = "serde"))]

use core::{
  fmt,
  future::Future,
  pin::Pin,
  task::{Context, Poll, Waker},
  time::Duration,
};
use std::{
  collections::VecDeque,
  sync::{Arc, Mutex},
};

#[cfg(any(feature = "ureq", feature = "reqwest"))]
use edgecurl::transport::HttpClientOptions;
use edgecurl::{
  http::{AsyncHttpClient, SyncHttpClient, build_raw_request},
  proto::{
    AuthRequirement, DefaultJsonCodec, EdgeXTransportSigner, EncodedBody, EncodedRequest,
    EndpointHost, EndpointOptions, Endpoints, Environment, HttpMethod, SigningError,
    TransportAuthHeaders, TransportSignRequest, WsPrivateEvent, WsPublicEvent, WsSessionConfig,
    http::{account::PostUpdateLeverageSetting, public::GetServerTime},
    network::{API_KEY_HEADER, PASSPHRASE_HEADER, SIGNATURE_HEADER, TIMESTAMP_HEADER},
    ws::HeartbeatConfig,
  },
  transport::{
    AsyncHttpTransport, AsyncWsConnector, AsyncWsTransport, BoxHttpFuture, BoxWsFuture,
    RawHttpRequest, RawHttpResponse, ResolvedWsConnectOptions, SyncHttpTransport, SyncWsConnector,
    SyncWsTransport, WsConnectOptions, WsFrame,
    http_types::{HeaderMap, StatusCode, Version},
  },
  types::{
    AccountId, ContractId, Decimal, DepthLevel, TimestampMs, Utf8Bytes,
    rest::private::account::UpdateLeverageRequest, ws::WsChannel,
  },
  ws::{
    AsyncWsPrivateClient, AsyncWsPublicClient, SyncWsPrivateClient, SyncWsPublicClient,
    WsClientOptions, build_private_connect_options, build_public_connect_options,
  },
};

fn block_on<F: Future>(fut: F) -> F::Output {
  let mut cx = Context::from_waker(Waker::noop());
  let mut fut = Box::pin(fut);
  loop {
    match Pin::as_mut(&mut fut).poll(&mut cx) {
      Poll::Ready(out) => return out,
      Poll::Pending => std::thread::yield_now(),
    }
  }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct MockErr(&'static str);

impl fmt::Display for MockErr {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(self.0)
  }
}

impl std::error::Error for MockErr {}

#[derive(Debug, Clone)]
struct MockSigner {
  api_key: &'static str,
  passphrase: &'static str,
  signature: &'static str,
  fail: bool,
}

impl MockSigner {
  fn ok() -> Self {
    Self {
      api_key: "cov-secret-key",
      passphrase: "cov-secret-pass",
      signature: "abcdef0123456789",
      fail: false,
    }
  }

  fn failing() -> Self {
    Self {
      fail: true,
      ..Self::ok()
    }
  }

  fn invalid_header() -> Self {
    Self {
      api_key: "bad\nkey",
      ..Self::ok()
    }
  }
}

impl EdgeXTransportSigner for MockSigner {
  fn api_key(&self) -> &str {
    self.api_key
  }

  fn passphrase(&self) -> &str {
    self.passphrase
  }

  fn sign_hmac_sha256(&self, _request: &TransportSignRequest) -> Result<Utf8Bytes, SigningError> {
    if self.fail {
      return Err(SigningError::SignerFailed(Utf8Bytes::from_static(
        "mock signer failure",
      )));
    }
    Ok(Utf8Bytes::from_static(self.signature))
  }
}

#[derive(Debug)]
struct MockHttp {
  requests: Mutex<Vec<RawHttpRequest>>,
  responses: Mutex<VecDeque<Result<RawHttpResponse, MockErr>>>,
}

impl MockHttp {
  fn new(responses: Vec<Result<RawHttpResponse, MockErr>>) -> Self {
    Self {
      requests: Mutex::new(Vec::new()),
      responses: Mutex::new(responses.into()),
    }
  }
}

impl SyncHttpTransport for MockHttp {
  type Error = MockErr;

  fn send(&self, request: RawHttpRequest) -> Result<RawHttpResponse, Self::Error> {
    self.requests.lock().unwrap().push(request);
    self
      .responses
      .lock()
      .unwrap()
      .pop_front()
      .unwrap_or(Err(MockErr("no mock response")))
  }
}

impl AsyncHttpTransport for MockHttp {
  type Error = MockErr;

  fn send<'a>(
    &'a self,
    request: RawHttpRequest,
  ) -> BoxHttpFuture<'a, Result<RawHttpResponse, Self::Error>> {
    let res = SyncHttpTransport::send(self, request);
    Box::pin(async move { res })
  }
}

fn raw_response(status: u16, body: &[u8]) -> RawHttpResponse {
  RawHttpResponse::new(
    StatusCode::from_u16(status).unwrap(),
    Version::HTTP_11,
    HeaderMap::new(),
    body.to_vec(),
  )
}

#[derive(Debug)]
struct MockWs {
  sent: Vec<WsFrame>,
  inbound: VecDeque<Result<Option<WsFrame>, MockErr>>,
  fail_send: bool,
  fail_close: bool,
  closed: bool,
}

impl MockWs {
  fn new(inbound: Vec<Result<Option<WsFrame>, MockErr>>) -> Self {
    Self {
      sent: Vec::new(),
      inbound: inbound.into(),
      fail_send: false,
      fail_close: false,
      closed: false,
    }
  }
}

impl SyncWsTransport for MockWs {
  type Error = MockErr;

  fn send_frame(&mut self, frame: WsFrame) -> Result<(), Self::Error> {
    if self.fail_send {
      return Err(MockErr("send failed"));
    }
    self.sent.push(frame);
    Ok(())
  }

  fn read_frame(&mut self, _timeout: Option<Duration>) -> Result<Option<WsFrame>, Self::Error> {
    self.inbound.pop_front().unwrap_or(Ok(Some(WsFrame::Close)))
  }

  fn close(&mut self) -> Result<(), Self::Error> {
    if self.fail_close {
      return Err(MockErr("close failed"));
    }
    self.closed = true;
    Ok(())
  }
}

impl AsyncWsTransport for MockWs {
  type Error = MockErr;

  fn send_frame(&mut self, frame: WsFrame) -> BoxWsFuture<'_, Result<(), Self::Error>> {
    let res = SyncWsTransport::send_frame(self, frame);
    Box::pin(async move { res })
  }

  fn read_frame(&mut self) -> BoxWsFuture<'_, Result<Option<WsFrame>, Self::Error>> {
    let res = self.inbound.pop_front().unwrap_or(Ok(None));
    Box::pin(async move { res })
  }

  fn close(&mut self) -> BoxWsFuture<'_, Result<(), Self::Error>> {
    let res = SyncWsTransport::close(self);
    Box::pin(async move { res })
  }
}

#[derive(Debug)]
struct MockWsConnector {
  fail_connect: bool,
  seen_url: Mutex<Option<String>>,
  seen_headers: Mutex<Option<HeaderMap>>,
  inbound: Mutex<Vec<Result<Option<WsFrame>, MockErr>>>,
}

impl MockWsConnector {
  fn new(inbound: Vec<Result<Option<WsFrame>, MockErr>>) -> Self {
    Self {
      fail_connect: false,
      seen_url: Mutex::new(None),
      seen_headers: Mutex::new(None),
      inbound: Mutex::new(inbound),
    }
  }

  fn failing() -> Self {
    Self {
      fail_connect: true,
      seen_url: Mutex::new(None),
      seen_headers: Mutex::new(None),
      inbound: Mutex::new(Vec::new()),
    }
  }
}

impl SyncWsConnector for MockWsConnector {
  type Transport = MockWs;

  fn connect(
    &self,
    options: &ResolvedWsConnectOptions,
  ) -> Result<Self::Transport, <Self::Transport as SyncWsTransport>::Error> {
    if self.fail_connect {
      return Err(MockErr("connect failed"));
    }
    *self.seen_url.lock().unwrap() = Some(options.ws_url().to_owned());
    *self.seen_headers.lock().unwrap() = Some(options.default_headers().clone());
    let frames = core::mem::take(&mut *self.inbound.lock().unwrap());
    Ok(MockWs::new(frames))
  }
}

impl AsyncWsConnector for MockWsConnector {
  type Transport = MockWs;

  fn connect<'a>(
    &'a self,
    options: &'a ResolvedWsConnectOptions,
  ) -> BoxWsFuture<'a, Result<Self::Transport, <Self::Transport as AsyncWsTransport>::Error>> {
    let res = SyncWsConnector::connect(self, options);
    Box::pin(async move { res })
  }
}

#[test]
fn http_clients_sync_async_accessors_signing_codecs_and_errors() {
  let ep = Endpoints::mainnet();
  let ts = TimestampMs::new(1_773_302_047_172);
  let auth = TransportAuthHeaders::new(
    Utf8Bytes::from_static("k"),
    Utf8Bytes::from_static("p"),
    ts,
    Utf8Bytes::from_static("sig"),
  );
  let encoded = EncodedRequest::new(
    EndpointHost::SpotRest,
    HttpMethod::Post,
    Utf8Bytes::from_static("/api/v1/private/unified-asset/getFeeByAssetFlow"),
    EncodedBody::Json(b"{}".to_vec()),
    AuthRequirement::TransportHmac,
    1,
    false,
  );
  let raw = build_raw_request(&ep, &encoded, Some(&auth)).unwrap();
  assert_eq!(
    raw.url(),
    "https://spot.edgex.exchange/api/v1/private/unified-asset/getFeeByAssetFlow"
  );
  assert!(raw.headers().contains_key("content-type"));
  assert!(raw.headers().contains_key(API_KEY_HEADER));
  assert!(raw.headers().contains_key(PASSPHRASE_HEADER));
  assert!(raw.headers().contains_key(TIMESTAMP_HEADER));
  assert!(raw.headers().contains_key(SIGNATURE_HEADER));

  // Invalid header value rejected with Options error.
  let bad_auth = TransportAuthHeaders::new(
    Utf8Bytes::from_static("bad\r\nkey"),
    Utf8Bytes::from_static("p"),
    ts,
    Utf8Bytes::from_static("sig"),
  );
  assert!(build_raw_request(&ep, &encoded, Some(&bad_auth)).is_err());

  let bad_opts = EndpointOptions::official(Environment::Mainnet).with_perps_rest_url("ftp://bad");
  assert!(SyncHttpClient::from_endpoint_options(&bad_opts, MockHttp::new(vec![])).is_err());
  assert!(AsyncHttpClient::from_endpoint_options(&bad_opts, MockHttp::new(vec![])).is_err());

  let time_json = br#"{"code":"SUCCESS","data":{"timeMillis":"1797304285430"}}"#;
  let void_json = br#"{"code":"SUCCESS","data":null}"#;
  let aid = AccountId::new(1);
  let cid = ContractId::new(30_000_001);
  let lev_op =
    PostUpdateLeverageSetting::new(UpdateLeverageRequest::new(aid, cid, Decimal::from(5_u32)));
  let bad_lev_op =
    PostUpdateLeverageSetting::new(UpdateLeverageRequest::new(aid, cid, Decimal::ZERO));

  // SyncHttpClient full surface.
  let shared_signer: Arc<dyn EdgeXTransportSigner + Send + Sync> = Arc::new(MockSigner::ok());
  let mut sync_client = SyncHttpClient::from_endpoint_options(
    &EndpointOptions::official(Environment::Mainnet),
    MockHttp::new(vec![
      Ok(raw_response(200, time_json)),
      Ok(raw_response(200, b"not-json")),
      Ok(raw_response(200, void_json)),
      Ok(raw_response(200, time_json)),
      Ok(raw_response(200, void_json)),
    ]),
  )
  .unwrap()
  .with_transport_signer(MockSigner::ok())
  .with_shared_transport_signer(Arc::clone(&shared_signer))
  .with_clock_offset_ms(-150);
  assert_eq!(sync_client.endpoints().environment(), Environment::Mainnet);
  assert!(sync_client.has_transport_signer());
  assert_eq!(sync_client.clock_offset_ms(), -150);
  assert!(format!("{sync_client:?}").contains("has_transport_signer: true"));
  let _ = sync_client.transport_mut();

  let st = sync_client
    .execute_with_codec(&GetServerTime::new(), &DefaultJsonCodec::default())
    .unwrap()
    .into_body();
  assert_eq!(st.time_millis(), TimestampMs::new(1_797_304_285_430));
  let dec_err = sync_client.execute(&GetServerTime::new()).unwrap_err();
  assert!(dec_err.is_decode());
  assert!(dec_err.to_string().contains("(HTTP 200)"));

  sync_client.execute(&lev_op).unwrap();
  assert!(sync_client.execute(&bad_lev_op).unwrap_err().is_encode());

  // execute_signed works on both public and private operations.
  let st_signed = sync_client
    .execute_signed(&GetServerTime::new(), &MockSigner::ok(), ts)
    .unwrap()
    .into_body();
  assert_eq!(st_signed.time_millis(), TimestampMs::new(1_797_304_285_430));
  sync_client
    .execute_signed_with_codec(&lev_op, &MockSigner::ok(), ts, &DefaultJsonCodec::default())
    .unwrap();

  // Failing signer and invalid header value error paths on sync client.
  assert!(
    sync_client
      .execute_signed(&lev_op, &MockSigner::failing(), ts)
      .unwrap_err()
      .is_signing()
  );
  assert!(
    sync_client
      .execute_signed(&lev_op, &MockSigner::invalid_header(), ts)
      .unwrap_err()
      .is_options()
  );
  let inner_sync = sync_client.into_transport();
  assert_eq!(inner_sync.requests.lock().unwrap().len(), 5);

  // Sync client without signer fails with MissingTransportSigner.
  let no_signer_sync = SyncHttpClient::new(Endpoints::mainnet(), MockHttp::new(vec![]));
  assert!(!no_signer_sync.has_transport_signer());
  assert!(
    no_signer_sync
      .execute(&lev_op)
      .unwrap_err()
      .is_missing_transport_signer()
  );

  // AsyncHttpClient full surface.
  let mut async_client = AsyncHttpClient::new(
    Endpoints::mainnet(),
    MockHttp::new(vec![
      Ok(raw_response(200, time_json)),
      Err(MockErr("timeout")),
      Ok(raw_response(500, b"boom")),
      Ok(raw_response(200, void_json)),
      Ok(raw_response(200, time_json)),
      Ok(raw_response(200, void_json)),
    ]),
  )
  .with_shared_transport_signer(shared_signer)
  .with_clock_offset_ms(250);
  assert_eq!(async_client.endpoints().environment(), Environment::Mainnet);
  assert!(async_client.has_transport_signer());
  assert_eq!(async_client.clock_offset_ms(), 250);
  assert!(format!("{async_client:?}").contains("clock_offset_ms: 250"));
  let _ = async_client.transport_mut();

  let st2 =
    block_on(async_client.execute_with_codec(&GetServerTime::new(), &DefaultJsonCodec::default()))
      .unwrap()
      .into_body();
  assert_eq!(st2.time_millis(), TimestampMs::new(1_797_304_285_430));
  assert!(
    block_on(async_client.execute(&GetServerTime::new()))
      .unwrap_err()
      .is_transport()
  );
  assert!(
    block_on(async_client.execute(&GetServerTime::new()))
      .unwrap_err()
      .is_decode()
  );
  block_on(async_client.execute(&lev_op)).unwrap();
  assert!(
    block_on(async_client.execute(&bad_lev_op))
      .unwrap_err()
      .is_encode()
  );
  let _ =
    block_on(async_client.execute_signed(&GetServerTime::new(), &MockSigner::ok(), ts)).unwrap();
  block_on(async_client.execute_signed_with_codec(
    &lev_op,
    &MockSigner::ok(),
    ts,
    &DefaultJsonCodec::default(),
  ))
  .unwrap();
  assert!(
    block_on(async_client.execute_signed(&lev_op, &MockSigner::failing(), ts))
      .unwrap_err()
      .is_signing()
  );
  assert!(
    block_on(async_client.execute_signed(&lev_op, &MockSigner::invalid_header(), ts))
      .unwrap_err()
      .is_options()
  );
  let inner_async = async_client.into_transport();
  assert_eq!(inner_async.requests.lock().unwrap().len(), 6);

  #[cfg(feature = "ureq")]
  {
    let u = edgecurl::UreqHttpClient::mainnet();
    assert_eq!(u.clone().endpoints().environment(), Environment::Mainnet);
    let u_err =
      edgecurl::UreqHttpClient::from_options(&bad_opts, &HttpClientOptions::new()).unwrap_err();
    assert!(u_err.is_endpoint_config());
    let u_opt_err = edgecurl::UreqHttpClient::from_options(
      &EndpointOptions::official(Environment::Mainnet),
      &HttpClientOptions::new().with_timeout(Duration::ZERO),
    )
    .unwrap_err();
    assert!(u_opt_err.is_options());
  }
  #[cfg(feature = "reqwest")]
  {
    let r = edgecurl::ReqwestHttpClient::mainnet();
    assert_eq!(r.clone().endpoints().environment(), Environment::Mainnet);
    let r_err =
      edgecurl::ReqwestHttpClient::from_options(&bad_opts, &HttpClientOptions::new()).unwrap_err();
    assert!(r_err.is_endpoint_config());
    let r_opt_err = edgecurl::ReqwestHttpClient::from_options(
      &EndpointOptions::official(Environment::Mainnet),
      &HttpClientOptions::new().with_timeout(Duration::ZERO),
    )
    .unwrap_err();
    assert!(r_opt_err.is_options());
  }
}

#[test]
fn ws_options_and_public_sync_async_complete_frame_coverage() {
  let zero_cfg =
    WsSessionConfig::new().with_heartbeat(HeartbeatConfig::new().with_ping_interval_ms(0));
  let no_pong_timeout_cfg = WsSessionConfig::new().with_heartbeat(
    HeartbeatConfig::new()
      .with_ping_interval_ms(5_000)
      .with_pong_timeout_ms(0),
  );
  let opts = WsClientOptions::default()
    .with_endpoints(EndpointOptions::official(Environment::Mainnet))
    .with_connect_options(WsConnectOptions::new(Environment::Mainnet.public_ws_url()))
    .with_session_config(zero_cfg)
    .with_clock_offset_ms(-50);
  assert_eq!(opts.endpoints().environment(), Environment::Mainnet);
  assert_eq!(opts.session_config(), zero_cfg);
  assert_eq!(opts.clock_offset_ms(), -50);
  assert_eq!(
    opts.connect_options(),
    &WsConnectOptions::new(Environment::Mainnet.public_ws_url())
  );

  let ep = Endpoints::mainnet();
  let pub_resolved = build_public_connect_options(&ep, opts.connect_options()).unwrap();
  assert_eq!(pub_resolved.ws_url(), Environment::Mainnet.public_ws_url());

  // Connect errors (bad endpoint, bad connect options, transport connect failure).
  let bad_pub_opts = WsClientOptions::mainnet().with_endpoints(
    EndpointOptions::official(Environment::Mainnet).with_public_ws_url("http://bad"),
  );
  let bad_connect_opts = WsClientOptions::mainnet().with_connect_options(
    WsConnectOptions::new(Environment::Mainnet.public_ws_url())
      .with_connect_timeout(Duration::ZERO),
  );
  assert!(
    SyncWsPublicClient::connect(&MockWsConnector::new(vec![]), &bad_pub_opts)
      .unwrap_err()
      .is_endpoint_config()
  );
  assert!(
    SyncWsPublicClient::connect(&MockWsConnector::new(vec![]), &bad_connect_opts)
      .unwrap_err()
      .is_options()
  );
  assert!(
    SyncWsPublicClient::connect(&MockWsConnector::failing(), &opts)
      .unwrap_err()
      .is_transport()
  );
  assert!(
    block_on(AsyncWsPublicClient::connect(
      &MockWsConnector::new(vec![]),
      &bad_pub_opts
    ))
    .unwrap_err()
    .is_endpoint_config()
  );
  assert!(
    block_on(AsyncWsPublicClient::connect(
      &MockWsConnector::new(vec![]),
      &bad_connect_opts
    ))
    .unwrap_err()
    .is_options()
  );
  assert!(
    block_on(AsyncWsPublicClient::connect(
      &MockWsConnector::failing(),
      &opts
    ))
    .unwrap_err()
    .is_transport()
  );

  // SyncWsPublicClient: Text, Binary (valid & invalid UTF-8), Ping, Pong, None timeout, ServerError, Close, ReconnectRequired.
  let cid = ContractId::new(30_000_001);
  let connected_frame = r#"{"sid":"sid-cov-1","type":"connected"}"#;
  let unsub_frame = r#"{"type":"unsubscribed","channel":"ticker.30000001"}"#;
  let err_frame = r#"{"type":"error","code":"INVALID_PARAMETER","msg":"bad channel"}"#;
  let sync_conn = MockWsConnector::new(vec![
    Ok(None),                            // (Some, None) -> Ok(None)
    Ok(Some(WsFrame::Pong(vec![1]))),    // Pong updates heartbeat, loops
    Ok(Some(WsFrame::Ping(vec![2, 3]))), // Ping -> SendPong flushed, loops
    Ok(Some(WsFrame::Binary(connected_frame.as_bytes().to_vec()))),
    Ok(Some(WsFrame::Text(unsub_frame.to_owned()))),
    Ok(Some(WsFrame::Text(err_frame.to_owned()))),
    Ok(Some(WsFrame::Binary(vec![0xff, 0xfe]))),
    Err(MockErr("read boom")),
    Ok(Some(WsFrame::Close)),
  ]);
  let mut sync_pub = SyncWsPublicClient::connect(&sync_conn, &opts).unwrap();
  assert_eq!(
    sync_conn.seen_url.lock().unwrap().as_deref(),
    Some(Environment::Mainnet.public_ws_url())
  );
  assert!(sync_conn.seen_headers.lock().unwrap().is_some());
  assert_eq!(sync_pub.endpoints().environment(), Environment::Mainnet);
  assert_eq!(sync_pub.next_timeout_delay(), None);
  assert!(sync_pub.session().is_connected());
  let _ = sync_pub.session_mut();

  assert!(
    sync_pub
      .subscribe_channel(WsChannel::depth(cid, DepthLevel::L15))
      .unwrap()
  );
  assert!(
    sync_pub
      .unsubscribe_channel(WsChannel::depth(cid, DepthLevel::L15))
      .unwrap()
  );
  assert!(sync_pub.subscribe_raw("ticker.30000001").unwrap());
  assert!(sync_pub.unsubscribe_raw("ticker.30000001").unwrap());
  assert!(sync_pub.subscribe_raw("").unwrap_err().is_protocol());

  assert_eq!(
    sync_pub.next_event(None).unwrap(),
    Some(WsPublicEvent::TransportConnected)
  );
  assert!(
    sync_pub
      .next_event(Some(Duration::from_millis(5)))
      .unwrap()
      .is_none()
  );
  assert!(
    sync_pub
      .next_event_with_codec(None, &DefaultJsonCodec::default())
      .unwrap()
      .unwrap()
      .is_connected()
  );
  assert!(
    sync_pub
      .transport()
      .sent
      .contains(&WsFrame::Pong(vec![2, 3]))
  );
  assert!(
    sync_pub
      .next_event(None)
      .unwrap()
      .unwrap()
      .is_unsubscribed()
  );
  assert!(sync_pub.next_event(None).unwrap_err().is_protocol());
  assert!(sync_pub.next_event(None).unwrap_err().is_protocol());
  assert!(sync_pub.next_event(None).unwrap_err().is_transport());
  assert!(sync_pub.next_event(None).unwrap_err().is_closed());

  // Timed SyncWsPublicClient: (Some, Some), (None, Some), pong_timeout==0 delay, ReconnectRequired, send/close errors.
  let no_pong_opts = WsClientOptions::mainnet().with_session_config(no_pong_timeout_cfg);
  let no_pong_client =
    SyncWsPublicClient::connect(&MockWsConnector::new(vec![]), &no_pong_opts).unwrap();
  assert_eq!(
    no_pong_client.next_timeout_delay(),
    Some(Duration::from_millis(5_000))
  );

  let timed_conn = MockWsConnector::new(vec![Ok(None), Ok(None)]);
  let mut timed_pub =
    SyncWsPublicClient::connect(&timed_conn, &WsClientOptions::mainnet()).unwrap();
  assert_eq!(
    timed_pub.next_timeout_delay(),
    Some(Duration::from_millis(10_000))
  );
  assert_eq!(
    timed_pub.next_event(None).unwrap(),
    Some(WsPublicEvent::TransportConnected)
  );
  assert!(
    timed_pub
      .next_event(Some(Duration::from_secs(60)))
      .unwrap()
      .is_none()
  );
  assert!(timed_pub.next_event(None).unwrap().is_none());

  // Heartbeat tick -> client ping -> pong timeout -> ReconnectRequired.
  timed_pub.session_mut().on_tick(20_000);
  assert_eq!(timed_pub.flush_outbound().unwrap(), 1);
  timed_pub.session_mut().on_tick(30_000);
  assert!(
    timed_pub
      .flush_outbound()
      .unwrap_err()
      .is_reconnect_required()
  );

  // Send and close transport errors.
  let mut err_pub =
    SyncWsPublicClient::connect(&MockWsConnector::new(vec![]), &WsClientOptions::mainnet())
      .unwrap();
  err_pub.transport_mut().fail_send = true;
  assert!(
    err_pub
      .subscribe_raw("metadata")
      .unwrap_err()
      .is_transport()
  );
  err_pub.transport_mut().fail_close = true;
  assert!(err_pub.close().unwrap_err().is_transport());
  let _ = err_pub.into_transport();

  // AsyncWsPublicClient complete coverage.
  let async_conn = MockWsConnector::new(vec![
    Ok(Some(WsFrame::Pong(vec![]))),
    Ok(Some(WsFrame::Ping(vec![7]))),
    Ok(Some(WsFrame::Binary(connected_frame.as_bytes().to_vec()))),
    Ok(Some(WsFrame::Text(unsub_frame.to_owned()))),
    Ok(Some(WsFrame::Binary(vec![0xff]))),
    Err(MockErr("async pub read boom")),
    Ok(None),
  ]);
  let mut async_pub = block_on(AsyncWsPublicClient::connect(
    &async_conn,
    &WsClientOptions::mainnet(),
  ))
  .unwrap();
  assert_eq!(async_pub.endpoints().environment(), Environment::Mainnet);
  assert!(async_pub.next_timeout_delay().is_some());
  assert!(async_pub.session().is_connected());
  let _ = async_pub.session_mut();
  let _ = async_pub.transport_mut();

  assert!(block_on(async_pub.subscribe_channel(WsChannel::depth(cid, DepthLevel::L15))).unwrap());
  assert!(block_on(async_pub.unsubscribe_channel(WsChannel::depth(cid, DepthLevel::L15))).unwrap());
  assert!(block_on(async_pub.subscribe_raw("ticker.30000001")).unwrap());
  assert!(block_on(async_pub.unsubscribe_raw("ticker.30000001")).unwrap());
  assert_eq!(block_on(async_pub.tick_timeout()).unwrap(), 0);

  assert_eq!(
    block_on(async_pub.next_event()).unwrap(),
    WsPublicEvent::TransportConnected
  );
  assert!(
    block_on(async_pub.next_event_with_codec(&DefaultJsonCodec::default()))
      .unwrap()
      .is_connected()
  );
  assert!(async_pub.transport().sent.contains(&WsFrame::Pong(vec![7])));
  assert!(block_on(async_pub.next_event()).unwrap().is_unsubscribed());
  assert!(block_on(async_pub.next_event()).unwrap_err().is_protocol());
  assert!(block_on(async_pub.next_event()).unwrap_err().is_transport());
  assert!(block_on(async_pub.next_event()).unwrap_err().is_closed());
  block_on(async_pub.close()).unwrap();
  assert!(async_pub.into_transport().closed);

  // Async ReconnectRequired path.
  let mut async_reconn = block_on(AsyncWsPublicClient::connect(
    &MockWsConnector::new(vec![]),
    &WsClientOptions::mainnet(),
  ))
  .unwrap();
  async_reconn.session_mut().on_tick(20_000);
  assert_eq!(block_on(async_reconn.flush_outbound()).unwrap(), 1);
  async_reconn.session_mut().on_tick(30_000);
  assert!(
    block_on(async_reconn.flush_outbound())
      .unwrap_err()
      .is_reconnect_required()
  );

  #[cfg(feature = "tungstenite")]
  assert!(
    edgecurl::TungsteniteWsPublicClient::connect_default(&bad_pub_opts)
      .unwrap_err()
      .is_endpoint_config()
  );
  #[cfg(feature = "tokio-tungstenite")]
  assert!(
    block_on(edgecurl::TokioTungsteniteWsPublicClient::connect_default(
      &bad_pub_opts
    ))
    .unwrap_err()
    .is_endpoint_config()
  );
}

#[test]
fn ws_private_sync_and_async_complete_coverage() {
  let aid = AccountId::new(729_074_578_726_322_703);
  let ts = TimestampMs::new(1_773_302_047_172);
  let signer = MockSigner::ok();
  let ep = Endpoints::mainnet();

  let auth = TransportAuthHeaders::new(
    Utf8Bytes::from_static("priv-k"),
    Utf8Bytes::from_static("priv-p"),
    ts,
    Utf8Bytes::from_static("priv-sig"),
  );
  let resolved = build_private_connect_options(
    &ep,
    aid,
    ts,
    &auth,
    &WsConnectOptions::new(Environment::Mainnet.private_ws_url()),
  )
  .unwrap();
  assert!(
    resolved
      .default_headers()
      .get(API_KEY_HEADER)
      .unwrap()
      .is_sensitive()
  );
  assert!(
    resolved
      .default_headers()
      .get(PASSPHRASE_HEADER)
      .unwrap()
      .is_sensitive()
  );
  assert!(
    resolved
      .default_headers()
      .get(SIGNATURE_HEADER)
      .unwrap()
      .is_sensitive()
  );

  let bad_priv_opts = WsClientOptions::mainnet().with_endpoints(
    EndpointOptions::official(Environment::Mainnet).with_private_ws_url("https://bad"),
  );
  assert!(
    SyncWsPrivateClient::connect(&MockWsConnector::new(vec![]), aid, &signer, &bad_priv_opts)
      .unwrap_err()
      .is_endpoint_config()
  );
  assert!(
    SyncWsPrivateClient::connect(
      &MockWsConnector::new(vec![]),
      aid,
      &MockSigner::failing(),
      &WsClientOptions::mainnet()
    )
    .unwrap_err()
    .is_signing()
  );
  assert!(
    SyncWsPrivateClient::connect(
      &MockWsConnector::new(vec![]),
      aid,
      &MockSigner::invalid_header(),
      &WsClientOptions::mainnet()
    )
    .unwrap_err()
    .is_options()
  );
  assert!(
    SyncWsPrivateClient::connect(
      &MockWsConnector::failing(),
      aid,
      &signer,
      &WsClientOptions::mainnet()
    )
    .unwrap_err()
    .is_transport()
  );

  assert!(
    block_on(AsyncWsPrivateClient::connect(
      &MockWsConnector::new(vec![]),
      aid,
      &signer,
      &bad_priv_opts
    ))
    .unwrap_err()
    .is_endpoint_config()
  );
  assert!(
    block_on(AsyncWsPrivateClient::connect(
      &MockWsConnector::new(vec![]),
      aid,
      &MockSigner::failing(),
      &WsClientOptions::mainnet()
    ))
    .unwrap_err()
    .is_signing()
  );
  assert!(
    block_on(AsyncWsPrivateClient::connect(
      &MockWsConnector::failing(),
      aid,
      &signer,
      &WsClientOptions::mainnet()
    ))
    .unwrap_err()
    .is_transport()
  );

  let connected_frame = r#"{"type":"connected","sid":"sid-priv-cov","time":"1797304285430"}"#;
  let snap_frame = r#"{"type":"trade-event","content":{"event":"Snapshot","version":10,"time":1797304286000,"accountId":0,"data":{"account":[{"id":"729074578726322703","status":"NORMAL"}]}}}"#;
  let gap_frame = r#"{"type":"trade-event","content":{"event":"ORDER_UPDATE","version":14,"time":1797304288000,"accountId":0,"data":{}}}"#;
  let reg_frame = r#"{"type":"trade-event","content":{"event":"ORDER_UPDATE","version":12,"time":1797304289000,"accountId":0,"data":{}}}"#;
  let ping_frame = r#"{"type":"ping","time":"1797304290000"}"#;
  let err_frame = r#"{"type":"error","code":"SIGNATURE_ERROR","msg":"expired"}"#;

  // SyncWsPrivateClient full frame & timeout coverage.
  let zero_cfg =
    WsSessionConfig::new().with_heartbeat(HeartbeatConfig::new().with_ping_interval_ms(0));
  let zero_opts = WsClientOptions::mainnet().with_session_config(zero_cfg);
  let sync_conn = MockWsConnector::new(vec![
    Ok(None),
    Ok(Some(WsFrame::Pong(vec![]))),
    Ok(Some(WsFrame::Ping(vec![5]))),
    Ok(Some(WsFrame::Text(connected_frame.to_owned()))),
    Ok(Some(WsFrame::Binary(snap_frame.as_bytes().to_vec()))),
    Ok(Some(WsFrame::Text(gap_frame.to_owned()))),
    Ok(Some(WsFrame::Text(reg_frame.to_owned()))),
    Ok(Some(WsFrame::Text(ping_frame.to_owned()))),
    Ok(Some(WsFrame::Text(err_frame.to_owned()))),
    Ok(Some(WsFrame::Binary(vec![0xff]))),
    Err(MockErr("priv read fail")),
    Ok(Some(WsFrame::Close)),
  ]);
  let mut sync_priv = SyncWsPrivateClient::connect(&sync_conn, aid, &signer, &zero_opts).unwrap();
  assert_eq!(sync_priv.endpoints().environment(), Environment::Mainnet);
  assert_eq!(sync_priv.next_timeout_delay(), None);
  assert!(sync_priv.session().is_connected());
  let _ = sync_priv.session_mut();
  let _ = sync_priv.transport_mut();

  assert_eq!(
    sync_priv.next_event(None).unwrap(),
    Some(WsPrivateEvent::TransportConnected)
  );
  assert!(
    sync_priv
      .next_event(Some(Duration::from_millis(5)))
      .unwrap()
      .is_none()
  );
  assert!(
    sync_priv
      .next_event_with_codec(None, &DefaultJsonCodec::default())
      .unwrap()
      .unwrap()
      .is_connected()
  );
  assert!(sync_priv.transport().sent.contains(&WsFrame::Pong(vec![5])));
  assert!(
    sync_priv
      .next_event(None)
      .unwrap()
      .unwrap()
      .is_trade_event()
  );
  assert_eq!(sync_priv.session().observed_account_id(), Some(aid));
  assert!(
    sync_priv
      .next_event(None)
      .unwrap()
      .unwrap()
      .is_version_gap()
  );
  assert!(
    sync_priv
      .next_event(None)
      .unwrap()
      .unwrap()
      .is_trade_event()
  );
  assert!(
    sync_priv
      .next_event(None)
      .unwrap()
      .unwrap()
      .is_version_regression()
  );
  assert!(
    sync_priv
      .next_event(None)
      .unwrap()
      .unwrap()
      .is_trade_event()
  );
  assert!(
    sync_priv
      .next_event(None)
      .unwrap()
      .unwrap()
      .is_server_ping()
  );
  assert!(sync_priv.transport().sent.contains(&WsFrame::Text(
    r#"{"type":"pong","time":"1797304290000"}"#.to_owned()
  )));
  assert!(sync_priv.next_event(None).unwrap_err().is_protocol());
  assert!(sync_priv.next_event(None).unwrap_err().is_protocol());
  assert!(sync_priv.next_event(None).unwrap_err().is_transport());
  assert!(sync_priv.next_event(None).unwrap_err().is_closed());
  sync_priv.close().unwrap();
  assert!(sync_priv.into_transport().closed);

  // SyncWsPrivateClient timed timeout arms + ReconnectRequired + send/close error.
  let mut timed_priv = SyncWsPrivateClient::connect_at(
    &MockWsConnector::new(vec![Ok(None), Ok(None)]),
    aid,
    &signer,
    ts,
    &WsClientOptions::mainnet(),
  )
  .unwrap();
  assert!(timed_priv.next_timeout_delay().is_some());
  assert_eq!(
    timed_priv.next_event(None).unwrap(),
    Some(WsPrivateEvent::TransportConnected)
  );
  assert!(
    timed_priv
      .next_event(Some(Duration::from_secs(60)))
      .unwrap()
      .is_none()
  );
  assert!(timed_priv.next_event(None).unwrap().is_none());
  timed_priv.session_mut().on_tick(20_000);
  assert_eq!(timed_priv.flush_outbound().unwrap(), 1);
  timed_priv.session_mut().on_tick(30_000);
  assert!(
    timed_priv
      .flush_outbound()
      .unwrap_err()
      .is_reconnect_required()
  );

  // Send and close transport errors on SyncWsPrivateClient.
  let mut err_priv = SyncWsPrivateClient::connect_at(
    &MockWsConnector::new(vec![]),
    aid,
    &signer,
    ts,
    &WsClientOptions::mainnet(),
  )
  .unwrap();
  err_priv.transport_mut().fail_send = true;
  err_priv.session_mut().on_tick(20_000);
  assert!(err_priv.flush_outbound().unwrap_err().is_transport());
  err_priv.transport_mut().fail_close = true;
  assert!(err_priv.close().unwrap_err().is_transport());
  let _ = err_priv.into_transport();

  // AsyncWsPrivateClient complete coverage.
  let async_conn = MockWsConnector::new(vec![
    Ok(Some(WsFrame::Pong(vec![]))),
    Ok(Some(WsFrame::Ping(vec![6]))),
    Ok(Some(WsFrame::Text(connected_frame.to_owned()))),
    Ok(Some(WsFrame::Binary(snap_frame.as_bytes().to_vec()))),
    Ok(Some(WsFrame::Text(ping_frame.to_owned()))),
    Ok(Some(WsFrame::Binary(vec![0xff]))),
    Err(MockErr("async priv read fail")),
    Ok(None),
  ]);
  let mut async_priv = block_on(AsyncWsPrivateClient::connect(
    &async_conn,
    aid,
    &signer,
    &WsClientOptions::mainnet(),
  ))
  .unwrap();
  assert_eq!(async_priv.endpoints().environment(), Environment::Mainnet);
  assert!(async_priv.next_timeout_delay().is_some());
  assert!(async_priv.session().is_connected());
  let _ = async_priv.session_mut();
  let _ = async_priv.transport_mut();
  assert_eq!(block_on(async_priv.tick_timeout()).unwrap(), 0);

  assert_eq!(
    block_on(async_priv.next_event()).unwrap(),
    WsPrivateEvent::TransportConnected
  );
  assert!(
    block_on(async_priv.next_event_with_codec(&DefaultJsonCodec::default()))
      .unwrap()
      .is_connected()
  );
  assert!(
    async_priv
      .transport()
      .sent
      .contains(&WsFrame::Pong(vec![6]))
  );
  assert!(block_on(async_priv.next_event()).unwrap().is_trade_event());
  assert!(block_on(async_priv.next_event()).unwrap().is_server_ping());
  assert!(block_on(async_priv.next_event()).unwrap_err().is_protocol());
  assert!(
    block_on(async_priv.next_event())
      .unwrap_err()
      .is_transport()
  );
  assert!(block_on(async_priv.next_event()).unwrap_err().is_closed());
  block_on(async_priv.close()).unwrap();
  assert!(async_priv.into_transport().closed);

  // Async Private ReconnectRequired.
  let mut async_priv_reconn = block_on(AsyncWsPrivateClient::connect_at(
    &MockWsConnector::new(vec![]),
    aid,
    &signer,
    ts,
    &WsClientOptions::mainnet(),
  ))
  .unwrap();
  async_priv_reconn.session_mut().on_tick(20_000);
  assert_eq!(block_on(async_priv_reconn.flush_outbound()).unwrap(), 1);
  async_priv_reconn.session_mut().on_tick(30_000);
  assert!(
    block_on(async_priv_reconn.flush_outbound())
      .unwrap_err()
      .is_reconnect_required()
  );

  #[cfg(feature = "tungstenite")]
  assert!(
    edgecurl::TungsteniteWsPrivateClient::connect_default(aid, &signer, &bad_priv_opts)
      .unwrap_err()
      .is_endpoint_config()
  );
  #[cfg(feature = "tokio-tungstenite")]
  assert!(
    block_on(edgecurl::TokioTungsteniteWsPrivateClient::connect_default(
      aid,
      &signer,
      &bad_priv_opts
    ))
    .unwrap_err()
    .is_endpoint_config()
  );
}
