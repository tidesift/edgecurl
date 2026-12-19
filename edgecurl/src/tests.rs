use super::VERSION;

#[test]
fn version_is_non_empty() {
  assert!(!VERSION.is_empty());
}

#[cfg(all(feature = "std", feature = "transport", feature = "serde"))]
mod transport_tests {
  use core::{
    fmt,
    future::Future,
    pin::Pin,
    task::{Context, Poll, Waker},
    time::Duration,
  };
  use std::{collections::VecDeque, sync::Mutex};

  use edgecurl_proto::{
    EdgeXTransportSigner, EndpointOptions, Environment, HttpMethod, SigningError,
    TransportSignRequest, WsPrivateEvent, WsPublicEvent,
    http::{
      account::PostUpdateLeverageSetting, asset::PostGetFeeByAssetFlow, public::GetServerTime,
    },
    network::{API_KEY_HEADER, PASSPHRASE_HEADER, SIGNATURE_HEADER, TIMESTAMP_HEADER},
  };
  use edgecurl_types::{
    AccountId, ContractId, Decimal, DepthLevel, EvmAddress, TimestampMs, Utf8Bytes,
    rest::private::{
      account::UpdateLeverageRequest,
      asset::{AssetFlowAttemptRequest, UnifiedAssetAttempt},
    },
    ws::WsChannel,
  };
  use tidecurl_transport::{
    AsyncHttpTransport, AsyncWsConnector, AsyncWsTransport, BoxHttpFuture, BoxWsFuture,
    RawHttpRequest, RawHttpResponse, ResolvedWsConnectOptions, SyncHttpTransport, SyncWsConnector,
    SyncWsTransport, WsFrame,
    http_types::{HeaderMap, StatusCode, Version},
  };

  use crate::{
    http::{AsyncHttpClient, SyncHttpClient},
    ws::{
      AsyncWsPrivateClient, AsyncWsPublicClient, SyncWsPrivateClient, SyncWsPublicClient,
      WsClientOptions,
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

  fn assert_send<T: Send>(_: &T) {}

  #[derive(Debug, Clone, PartialEq, Eq)]
  struct MockErr(&'static str);

  impl fmt::Display for MockErr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
      f.write_str(self.0)
    }
  }

  impl std::error::Error for MockErr {}

  #[derive(Debug, Clone)]
  struct StubSigner {
    api_key: &'static str,
    passphrase: &'static str,
    signature: &'static str,
  }

  impl Default for StubSigner {
    fn default() -> Self {
      Self {
        api_key: "edgex-secret-key",
        passphrase: "edgex-secret-passphrase",
        signature: "0123456789abcdefdeadbeef",
      }
    }
  }

  impl EdgeXTransportSigner for StubSigner {
    fn api_key(&self) -> &str {
      self.api_key
    }

    fn passphrase(&self) -> &str {
      self.passphrase
    }

    fn sign_hmac_sha256(&self, request: &TransportSignRequest) -> Result<Utf8Bytes, SigningError> {
      assert!(!request.canonical_bytes().is_empty());
      Ok(Utf8Bytes::from_static(self.signature))
    }
  }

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

    fn take_requests(&self) -> Vec<RawHttpRequest> {
      core::mem::take(&mut *self.requests.lock().unwrap())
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
        .unwrap_or(Err(MockErr("no mock HTTP response queued")))
    }
  }

  impl AsyncHttpTransport for MockHttp {
    type Error = MockErr;

    fn send<'a>(
      &'a self,
      request: RawHttpRequest,
    ) -> BoxHttpFuture<'a, Result<RawHttpResponse, Self::Error>> {
      let result = SyncHttpTransport::send(self, request);
      Box::pin(async move { result })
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

  #[test]
  fn sync_and_async_http_clients_route_multi_host_and_redact_hmac_headers() {
    let time_body = br#"{"code":"SUCCESS","data":{"timeMillis":"1797304285430"},"errorParam":null,"msg":null,"requestTime":"1797304285430","responseTime":"1797304285430","traceId":""}"#;
    let mock = MockHttp::new(vec![
      Ok(raw_response(200, time_body)),
      Err(MockErr("connection refused")),
    ]);
    let client = SyncHttpClient::official(Environment::Mainnet, mock);
    let st = client.execute(&GetServerTime::new()).unwrap();
    assert_eq!(st.time_millis(), TimestampMs::new(1_797_304_285_430));

    let err = client.execute(&GetServerTime::new()).unwrap_err();
    assert!(err.is_transport());

    let reqs = client.transport().take_requests();
    assert_eq!(reqs.len(), 2);
    assert_eq!(reqs[0].method(), HttpMethod::Get);
    assert_eq!(
      reqs[0].url(),
      "https://edgex-prod-v2.edgex.exchange/api/v2/public/meta/getServerTime"
    );
    assert!(!reqs[0].headers().contains_key(API_KEY_HEADER));

    // Private POST without signer fails with MissingTransportSigner.
    let aid = AccountId::new(729_074_578_726_322_703);
    let cid = ContractId::new(30_000_001);
    let lev_op =
      PostUpdateLeverageSetting::new(UpdateLeverageRequest::new(aid, cid, Decimal::from(10_u32)));
    let unauth = AsyncHttpClient::official(Environment::Mainnet, MockHttp::new(vec![]));
    let missing = block_on(unauth.execute(&lev_op)).unwrap_err();
    assert!(missing.is_missing_transport_signer());

    // Private Perps POST and Spot Unified Asset POST over AsyncHttpClient.
    let custom_ep = EndpointOptions::official(Environment::Mainnet)
      .with_perps_rest_url("https://perps.example")
      .with_spot_rest_url("https://spot.example");
    let attempt = UnifiedAssetAttempt::new(
      EvmAddress::from_static(EvmAddress::ZERO_STR),
      "perpv2",
      "729074578726322703",
      EvmAddress::from_static(EvmAddress::NATIVE_TOKEN_STR),
      Decimal::from(10_u32),
      Decimal::ZERO,
      "chain-42161",
      EvmAddress::ZERO_STR,
    );
    let fee_op = PostGetFeeByAssetFlow::new(AssetFlowAttemptRequest::new(attempt));
    let auth_client = AsyncHttpClient::from_endpoint_options(
      &custom_ep,
      MockHttp::new(vec![
        Ok(raw_response(200, br#"{"code":"SUCCESS","data":null}"#)),
        Ok(raw_response(
          200,
          br#"{"code":"SUCCESS","data":{"fee":"1.25"}}"#,
        )),
      ]),
    )
    .unwrap()
    .with_transport_signer(StubSigner::default());

    let fut = auth_client.execute(&lev_op);
    assert_send(&fut);
    block_on(fut).unwrap();

    let fee = block_on(auth_client.execute_signed(
      &fee_op,
      &StubSigner::default(),
      TimestampMs::new(1_773_302_047_172),
    ))
    .unwrap();
    assert_eq!(fee.fee(), Decimal::from_str_exact("1.25").unwrap());

    let reqs = auth_client.transport().take_requests();
    assert_eq!(reqs.len(), 2);
    assert_eq!(
      reqs[0].url(),
      "https://perps.example/api/v2/private/account/updateLeverageSetting"
    );
    assert_eq!(
      reqs[1].url(),
      "https://spot.example/api/v1/private/unified-asset/getFeeByAssetFlow"
    );

    let key_hdr = reqs[1].headers().get(API_KEY_HEADER).unwrap();
    let pass_hdr = reqs[1].headers().get(PASSPHRASE_HEADER).unwrap();
    let ts_hdr = reqs[1].headers().get(TIMESTAMP_HEADER).unwrap();
    let sig_hdr = reqs[1].headers().get(SIGNATURE_HEADER).unwrap();
    assert!(key_hdr.is_sensitive());
    assert!(pass_hdr.is_sensitive());
    assert!(!ts_hdr.is_sensitive());
    assert!(sig_hdr.is_sensitive());
    assert_eq!(ts_hdr.to_str().unwrap(), "1773302047172");

    let dbg = format!("{:?}", reqs[1]);
    assert!(!dbg.contains("edgex-secret-key"));
    assert!(!dbg.contains("edgex-secret-passphrase"));
    assert!(!dbg.contains("0123456789abcdefdeadbeef"));
  }

  struct MockWs {
    sent: Vec<WsFrame>,
    inbound: VecDeque<Option<WsFrame>>,
    closed: bool,
  }

  impl MockWs {
    fn new(inbound: Vec<Option<WsFrame>>) -> Self {
      Self {
        sent: Vec::new(),
        inbound: inbound.into(),
        closed: false,
      }
    }
  }

  impl SyncWsTransport for MockWs {
    type Error = MockErr;

    fn send_frame(&mut self, frame: WsFrame) -> Result<(), Self::Error> {
      self.sent.push(frame);
      Ok(())
    }

    fn read_frame(&mut self, _timeout: Option<Duration>) -> Result<Option<WsFrame>, Self::Error> {
      Ok(self.inbound.pop_front().unwrap_or(Some(WsFrame::Close)))
    }

    fn close(&mut self) -> Result<(), Self::Error> {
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
      let frame = self.inbound.pop_front().flatten();
      Box::pin(async move { Ok(frame) })
    }

    fn close(&mut self) -> BoxWsFuture<'_, Result<(), Self::Error>> {
      let res = SyncWsTransport::close(self);
      Box::pin(async move { res })
    }
  }

  struct MockWsConnector {
    seen_url: Mutex<Option<String>>,
    seen_headers: Mutex<Option<HeaderMap>>,
    inbound: Mutex<Vec<Option<WsFrame>>>,
  }

  impl MockWsConnector {
    fn new(inbound: Vec<Option<WsFrame>>) -> Self {
      Self {
        seen_url: Mutex::new(None),
        seen_headers: Mutex::new(None),
        inbound: Mutex::new(inbound),
      }
    }
  }

  impl SyncWsConnector for MockWsConnector {
    type Transport = MockWs;

    fn connect(
      &self,
      options: &ResolvedWsConnectOptions,
    ) -> Result<Self::Transport, <Self::Transport as SyncWsTransport>::Error> {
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
    ) -> BoxWsFuture<'a, Result<Self::Transport, <Self::Transport as AsyncWsTransport>::Error>>
    {
      let res = SyncWsConnector::connect(self, options);
      Box::pin(async move { res })
    }
  }

  #[test]
  fn sync_and_async_public_ws_clients_subscribe_reply_pings_and_decode_quotes() {
    let options = WsClientOptions::mainnet();
    let cid = ContractId::new(30_000_001);
    let conn = MockWsConnector::new(vec![
      Some(WsFrame::Ping(vec![9, 8])),
      Some(WsFrame::Text(
        r#"{"sid":"sid-pub-1","type":"connected"}"#.to_owned(),
      )),
      Some(WsFrame::Text(
        r#"{"type":"subscribed","channel":"depth.30000001.15"}"#.to_owned(),
      )),
      Some(WsFrame::Text(
        r#"{"type":"ping","time":"1797304299999"}"#.to_owned(),
      )),
      Some(WsFrame::Text(
        r#"{"type":"quote-event","channel":"depth.30000001.15","content":{"channel":"depth.30000001.15","dataType":"Snapshot","data":[{"asks":[{"price":"45340.0","size":"1.0"}],"bids":[{"price":"45339.0","size":"1.0"}],"contractId":"30000001","depthType":"SNAPSHOT","endVersion":"100","level":15,"startVersion":"99"}]}}"#
          .to_owned(),
      )),
      Some(WsFrame::Close),
    ]);

    let mut client = SyncWsPublicClient::connect(&conn, &options).unwrap();
    assert_eq!(
      conn.seen_url.lock().unwrap().as_deref(),
      Some(Environment::Mainnet.public_ws_url())
    );
    assert!(
      client
        .subscribe_channel(WsChannel::depth(cid, DepthLevel::L15))
        .unwrap()
    );
    assert_eq!(
      client.next_event(None).unwrap(),
      Some(WsPublicEvent::TransportConnected)
    );
    assert!(
      client
        .next_event(Some(Duration::from_millis(50)))
        .unwrap()
        .unwrap()
        .is_connected()
    );
    assert!(client.transport().sent.contains(&WsFrame::Pong(vec![9, 8])));
    assert!(client.next_event(None).unwrap().unwrap().is_subscribed());
    assert!(client.next_event(None).unwrap().unwrap().is_server_ping());
    assert!(client.transport().sent.contains(&WsFrame::Text(
      r#"{"type":"pong","time":"1797304299999"}"#.to_owned()
    )));
    assert!(client.next_event(None).unwrap().unwrap().is_quote_event());
    assert!(client.next_event(None).unwrap_err().is_closed());
    client.close().unwrap();
    assert!(client.transport().closed);

    // Async mirror.
    let async_conn = MockWsConnector::new(vec![
      Some(WsFrame::Text(
        r#"{"sid":"sid-pub-2","type":"connected"}"#.to_owned(),
      )),
      Some(WsFrame::Close),
    ]);
    let mut async_client = block_on(AsyncWsPublicClient::connect(&async_conn, &options)).unwrap();
    assert_eq!(
      block_on(async_client.next_event()).unwrap(),
      WsPublicEvent::TransportConnected
    );
    assert!(block_on(async_client.next_event()).unwrap().is_connected());
    assert!(block_on(async_client.next_event()).unwrap_err().is_closed());
  }

  #[test]
  fn sync_and_async_private_ws_clients_sign_upgrade_and_track_versions() {
    let options = WsClientOptions::mainnet();
    let aid = AccountId::new(729_074_578_726_322_703);
    let ts = TimestampMs::new(1_773_302_047_172);
    let signer = StubSigner::default();
    let snap = r#"{"type":"trade-event","content":{"event":"Snapshot","version":10,"time":1797304286000,"accountId":0,"data":{"account":[{"id":"729074578726322703","status":"NORMAL"}]}}}"#;

    let sync_conn = MockWsConnector::new(vec![
      Some(WsFrame::Text(snap.to_owned())),
      Some(WsFrame::Close),
    ]);
    let mut sync_client =
      SyncWsPrivateClient::connect_at(&sync_conn, aid, &signer, ts, &options).unwrap();
    assert_eq!(
      sync_conn.seen_url.lock().unwrap().as_deref(),
      Some(
        "wss://edgex-quote-prod-v2.edgex.exchange/api/v1/private/ws?accountId=729074578726322703&timestamp=1773302047172"
      )
    );
    let seen_headers = sync_conn.seen_headers.lock().unwrap().clone().unwrap();
    assert!(seen_headers.get(API_KEY_HEADER).unwrap().is_sensitive());
    assert!(seen_headers.get(PASSPHRASE_HEADER).unwrap().is_sensitive());
    assert!(!seen_headers.get(TIMESTAMP_HEADER).unwrap().is_sensitive());
    assert!(seen_headers.get(SIGNATURE_HEADER).unwrap().is_sensitive());

    assert_eq!(
      sync_client.next_event(None).unwrap(),
      Some(WsPrivateEvent::TransportConnected)
    );
    assert!(
      sync_client
        .next_event(None)
        .unwrap()
        .unwrap()
        .is_trade_event()
    );
    assert_eq!(sync_client.session().observed_account_id(), Some(aid));
    assert_eq!(sync_client.session().last_version(), Some(10));
    assert!(sync_client.next_event(None).unwrap_err().is_closed());

    let async_conn = MockWsConnector::new(vec![
      Some(WsFrame::Text(snap.to_owned())),
      Some(WsFrame::Close),
    ]);
    let mut async_client = block_on(AsyncWsPrivateClient::connect_at(
      &async_conn,
      aid,
      &signer,
      ts,
      &options,
    ))
    .unwrap();
    assert_eq!(
      block_on(async_client.next_event()).unwrap(),
      WsPrivateEvent::TransportConnected
    );
    assert!(
      block_on(async_client.next_event())
        .unwrap()
        .is_trade_event()
    );
    assert!(block_on(async_client.next_event()).unwrap_err().is_closed());
  }

  #[cfg(feature = "ureq")]
  #[test]
  fn ureq_http_client_constructs_from_options() {
    let client = crate::UreqHttpClient::mainnet();
    assert_eq!(client.endpoints().environment(), Environment::Mainnet);
    let custom = crate::UreqHttpClient::from_options(
      &EndpointOptions::official(Environment::Mainnet),
      &tidecurl_transport::HttpClientOptions::new().with_timeout(Duration::from_secs(5)),
    )
    .unwrap();
    assert_eq!(custom.endpoints().environment(), Environment::Mainnet);
  }

  #[cfg(feature = "reqwest")]
  #[test]
  fn reqwest_http_client_constructs_from_options() {
    let client = crate::ReqwestHttpClient::mainnet();
    assert_eq!(client.endpoints().environment(), Environment::Mainnet);
    let custom = crate::ReqwestHttpClient::from_options(
      &EndpointOptions::official(Environment::Mainnet),
      &tidecurl_transport::HttpClientOptions::new().with_timeout(Duration::from_secs(5)),
    )
    .unwrap();
    assert_eq!(custom.endpoints().environment(), Environment::Mainnet);
  }
}
