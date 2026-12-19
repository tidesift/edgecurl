use core::time::Duration;

use crate::{
  AuthRequirement, ClockOffsetTracker, EndpointConfigError, EndpointHost, EndpointUrlField,
  Environment, RateLimitHeaders, SlidingWindowConfig, VERSION,
  network::{
    API_KEY_HEADER, DEFAULT_RATE_LIMIT_WINDOW_MS, DEFAULT_REST_WEIGHT_LIMIT, EIP712_DOMAIN_NAME,
    EIP712_DOMAIN_VERSION, MAINNET_CHAIN_ID, MAINNET_COLLATERAL_COIN_ID, MAINNET_PERPS_REST_URL,
    MAINNET_PRIVATE_WS_URL, MAINNET_PUBLIC_WS_URL, MAINNET_SPOT_REST_URL,
    MAINNET_VERIFYING_CONTRACT, PASSPHRASE_HEADER, PRIVATE_WS_PATH, PUBLIC_WS_PATH,
    SIGNATURE_HEADER, TIMESTAMP_HEADER,
  },
  ws::{HeartbeatAction, HeartbeatConfig, HeartbeatTracker},
};

#[test]
fn core_network_constants_and_enums() {
  assert!(!VERSION.is_empty());
  assert_eq!(MAINNET_CHAIN_ID, 3_343);
  assert_eq!(MAINNET_COLLATERAL_COIN_ID, 1_000);
  assert_eq!(EIP712_DOMAIN_NAME, "EdgeX");
  assert_eq!(EIP712_DOMAIN_VERSION, "1");
  assert_eq!(
    MAINNET_VERIFYING_CONTRACT,
    "0xeeb3fb05cca17745cbdf193a9b16537efb68fac8"
  );
  assert_eq!(PUBLIC_WS_PATH, "/api/v1/public/ws");
  assert_eq!(PRIVATE_WS_PATH, "/api/v1/private/ws");
  assert_eq!(API_KEY_HEADER, "X-edgeX-Api-Key");
  assert_eq!(PASSPHRASE_HEADER, "X-edgeX-Passphrase");
  assert_eq!(TIMESTAMP_HEADER, "X-edgeX-Timestamp");
  assert_eq!(SIGNATURE_HEADER, "X-edgeX-Signature");

  let env = Environment::default();
  assert_eq!(env, Environment::Mainnet);
  assert_eq!(env.as_str(), "mainnet");
  assert_eq!(env.chain_id(), 3_343);
  assert_eq!(env.verifying_contract(), MAINNET_VERIFYING_CONTRACT);
  assert_eq!(env.perps_rest_url(), MAINNET_PERPS_REST_URL);
  assert_eq!(env.spot_rest_url(), MAINNET_SPOT_REST_URL);
  assert_eq!(env.public_ws_url(), MAINNET_PUBLIC_WS_URL);
  assert_eq!(env.private_ws_url(), MAINNET_PRIVATE_WS_URL);

  assert!(!EndpointHost::PerpsRest.is_websocket());
  assert!(!EndpointHost::SpotRest.is_websocket());
  assert!(EndpointHost::PublicWs.is_websocket());
  assert!(EndpointHost::PrivateWs.is_websocket());
  assert_eq!(
    EndpointHost::PublicWs.default_url(env),
    MAINNET_PUBLIC_WS_URL
  );
  assert_eq!(
    EndpointHost::SpotRest.default_url(env),
    MAINNET_SPOT_REST_URL
  );

  assert_eq!(EndpointUrlField::PerpsRest.as_str(), "perps_rest_url");
  assert_eq!(EndpointUrlField::SpotRest.as_str(), "spot_rest_url");
  assert_eq!(EndpointUrlField::PublicWs.as_str(), "public_ws_url");
  assert_eq!(EndpointUrlField::PrivateWs.as_str(), "private_ws_url");

  assert!(AuthRequirement::Public.is_public());
  assert!(AuthRequirement::TransportHmac.is_transport_hmac());
  assert!(AuthRequirement::TransportHmacAndL2Eip712.is_transport_hmac_and_l2_eip712());
}

#[test]
fn rate_limit_headers_clock_and_heartbeat() {
  let parsed = RateLimitHeaders::parse([
    ("X-RateLimit-Limit", "1200"),
    ("X-RateLimit-Remaining", "980"),
    ("X-RateLimit-Reset", "1797304300"),
    ("Retry-After", "8"),
  ]);
  assert_eq!(parsed.limit(), Some(1_200));
  assert_eq!(parsed.remaining(), Some(980));
  assert_eq!(parsed.reset(), Some(1_797_304_300));
  assert_eq!(parsed.retry_after(), Some(Duration::from_secs(8)));

  let mut clock = ClockOffsetTracker::new();
  clock.adjust_from_server_time_ms(5_000, 4_850);
  assert_eq!(clock.offset_ms(), -150);
  assert_eq!(clock.adjusted_timestamp_ms(10_000), 9_850);

  let cfg = SlidingWindowConfig::new(DEFAULT_REST_WEIGHT_LIMIT, DEFAULT_RATE_LIMIT_WINDOW_MS);
  assert_eq!(cfg.max_weight(), 1_200);

  let mut hb = HeartbeatTracker::new(
    HeartbeatConfig::new()
      .with_ping_interval_ms(20_000)
      .with_pong_timeout_ms(10_000),
    1_000,
  );
  assert_eq!(hb.tick(20_999), HeartbeatAction::None);
  assert_eq!(hb.tick(21_000), HeartbeatAction::SendPing);
  assert_eq!(hb.tick(31_000), HeartbeatAction::Reconnect);

  let err = EndpointConfigError::new(
    EndpointUrlField::SpotRest,
    tidecurl_utils::EndpointUrlError::Empty,
  );
  assert_eq!(err.field(), EndpointUrlField::SpotRest);

  // Display impls & default_url for all hosts/fields + unrelated header arm in RateLimitHeaders::parse.
  assert_eq!(std::format!("{}", Environment::Mainnet), "mainnet");
  assert_eq!(
    EndpointHost::PerpsRest.default_url(Environment::Mainnet),
    MAINNET_PERPS_REST_URL
  );
  assert_eq!(
    EndpointHost::PrivateWs.default_url(Environment::Mainnet),
    MAINNET_PRIVATE_WS_URL
  );
  assert_eq!(std::format!("{}", EndpointHost::PerpsRest), "perps_rest");
  assert_eq!(
    std::format!("{}", EndpointUrlField::PerpsRest),
    "perps_rest_url"
  );
  let ignored = RateLimitHeaders::parse([("content-type", "application/json")]);
  assert_eq!(ignored, RateLimitHeaders::default());
}

#[cfg(any(feature = "std", feature = "alloc"))]
mod alloc_tests {
  use core::time::Duration;
  use std::{boxed::Box, format};

  use edgecurl_types::{
    AccountId, ContractId, EvmAddress, HexData, MarginMode, Nonce, TimestampMs, TimestampSec,
    Utf8Bytes,
  };
  use tidecurl_utils::HttpMethod;

  use crate::{
    EdgeXEip712Domain, EdgeXL2Signer, EdgeXTransportSigner, Eip712SignPayload, EndpointHost,
    EndpointOptions, EndpointUrlField, Endpoints, Environment, L2BookState, LimitOrderSignParams,
    OrderBaseParams, RateLimitBudget, RateLimitHeaders, SetMarginPreferenceSignParams,
    SigningError, TransferSignParams, TransportSignRequest, WithdrawalSignParams,
    build_private_ws_sign_request, build_transport_sign_request_get, default_l2_expire_time_ms,
    encode_hmac_secret_key,
    network::{
      API_KEY_HEADER, MAINNET_CHAIN_ID, PASSPHRASE_HEADER, SIGNATURE_HEADER, TIMESTAMP_HEADER,
    },
    sign_l2_payload, sign_transport_request, split_and_sort_query_params,
  };

  struct StubTransportSigner;

  impl EdgeXTransportSigner for StubTransportSigner {
    fn api_key(&self) -> &str {
      "test-api-key-secret"
    }

    fn passphrase(&self) -> &str {
      "test-passphrase-secret"
    }

    fn sign_hmac_sha256(&self, request: &TransportSignRequest) -> Result<Utf8Bytes, SigningError> {
      assert!(!request.canonical_bytes().is_empty());
      Ok(Utf8Bytes::from_static("deadbeef0123456789abcdef"))
    }
  }

  struct StubL2Signer;

  impl EdgeXL2Signer for StubL2Signer {
    fn signer_address(&self) -> EvmAddress {
      EvmAddress::from_static("0x64895bC7F897b523399D2b73db0e382020a62Ecb")
    }

    fn sign_eip712(
      &self,
      domain: &EdgeXEip712Domain,
      payload: &Eip712SignPayload,
    ) -> Result<HexData, SigningError> {
      assert_eq!(domain.chain_id(), MAINNET_CHAIN_ID);
      assert!(!payload.primary_type().is_empty());
      Ok(HexData::from_static("0xabcdef0123456789"))
    }
  }

  #[test]
  fn multi_host_endpoints_and_private_ws_url() {
    let ep = Endpoints::mainnet();
    assert_eq!(ep.environment(), Environment::Mainnet);
    assert_eq!(
      ep.base_url_for(EndpointHost::PerpsRest),
      "https://edgex-prod-v2.edgex.exchange"
    );
    assert_eq!(
      ep.base_url_for(EndpointHost::SpotRest),
      "https://spot.edgex.exchange"
    );
    assert_eq!(
      ep.public_ws_url(),
      "wss://edgex-quote-prod-v2.edgex.exchange/api/v1/public/ws"
    );
    assert_eq!(
      ep.resolve_rest_url(
        EndpointHost::SpotRest,
        "/api/v1/private/unified-asset/getFeeByAssetFlow"
      )
      .as_str(),
      "https://spot.edgex.exchange/api/v1/private/unified-asset/getFeeByAssetFlow"
    );
    assert_eq!(
      ep.private_ws_connect_url(
        AccountId::new(724_625_476_626_153_743),
        TimestampMs::new(1_773_302_047_172),
      )
      .as_str(),
      "wss://edgex-quote-prod-v2.edgex.exchange/api/v1/private/ws?accountId=724625476626153743&timestamp=1773302047172"
    );

    let custom = EndpointOptions::official(Environment::Mainnet)
      .with_perps_rest_url("https://sandbox-perps.example.com")
      .with_spot_rest_url("https://sandbox-spot.example.com")
      .with_public_ws_url("wss://sandbox-ws.example.com/api/v1/public/ws")
      .with_private_ws_url("wss://sandbox-ws.example.com/api/v1/private/ws")
      .resolve()
      .unwrap();
    assert_eq!(
      custom.base_url_for(EndpointHost::PerpsRest),
      "https://sandbox-perps.example.com"
    );

    assert_eq!(
      EndpointOptions::official(Environment::Mainnet)
        .with_perps_rest_url("ftp://bad.example.com")
        .resolve()
        .unwrap_err()
        .field(),
      EndpointUrlField::PerpsRest
    );
    assert_eq!(
      EndpointOptions::official(Environment::Mainnet)
        .with_spot_rest_url("ws://bad.example.com")
        .resolve()
        .unwrap_err()
        .field(),
      EndpointUrlField::SpotRest
    );
    assert_eq!(
      EndpointOptions::official(Environment::Mainnet)
        .with_public_ws_url("https://bad.example.com")
        .resolve()
        .unwrap_err()
        .field(),
      EndpointUrlField::PublicWs
    );
    assert_eq!(
      EndpointOptions::official(Environment::Mainnet)
        .with_private_ws_url("https://bad.example.com")
        .resolve()
        .unwrap_err()
        .field(),
      EndpointUrlField::PrivateWs
    );
  }

  #[test]
  fn transport_hmac_canonicalization_base64_key_and_redaction() {
    // Critical edgeX V2 HMAC key quirk: Base64StdEncode(apiSecret.as_bytes()).
    assert_eq!(
      encode_hmac_secret_key("my-api-secret"),
      "bXktYXBpLXNlY3JldA=="
    );

    // Query splitting & lexicographical key sorting matches the official spec vector.
    let (uri, sorted) = split_and_sort_query_params(
      "/api/v2/private/account/getAccountAsset?size=10&accountId=724625476626153743",
    );
    assert_eq!(uri, "/api/v2/private/account/getAccountAsset");
    assert_eq!(sorted, "accountId=724625476626153743&size=10");

    let req = build_transport_sign_request_get(
      TimestampMs::new(1_773_302_047_172),
      HttpMethod::Get,
      "/api/v2/private/account/getAccountAsset?size=10&accountId=724625476626153743",
    );
    assert_eq!(
      req.canonical_message(),
      "1773302047172GET/api/v2/private/account/getAccountAssetaccountId=724625476626153743&size=10"
    );

    let ws_req = build_private_ws_sign_request(
      AccountId::new(724_625_476_626_153_743),
      TimestampMs::new(1_773_302_047_172),
    );
    assert_eq!(
      ws_req.canonical_message(),
      "1773302047172GET/api/v1/private/wsaccountId=724625476626153743&timestamp=1773302047172"
    );

    let headers = sign_transport_request(&StubTransportSigner, &ws_req).unwrap();
    let pairs = headers.as_header_pairs();
    assert_eq!(pairs[0], (API_KEY_HEADER, "test-api-key-secret"));
    assert_eq!(pairs[1], (PASSPHRASE_HEADER, "test-passphrase-secret"));
    assert_eq!(pairs[2], (TIMESTAMP_HEADER, "1773302047172"));
    assert_eq!(pairs[3], (SIGNATURE_HEADER, "deadbeef0123456789abcdef"));

    // Debug output must never leak credentials.
    let dbg = format!("{headers:?}");
    assert!(dbg.contains("[REDACTED]"));
    assert!(!dbg.contains("test-api-key-secret"));
    assert!(!dbg.contains("test-passphrase-secret"));
    assert!(!dbg.contains("deadbeef0123456789abcdef"));
  }

  #[test]
  fn eip712_l2_signing_boundary_and_expiry_math() {
    // 2026-01-01T00:30:00Z -> next full UTC hour is 01:00:00Z (+30 min) + 14 days.
    let half_hour_ms: i64 = 1_800_000;
    let exp = default_l2_expire_time_ms(half_hour_ms);
    assert_eq!(exp.as_millis(), 3_600_000 + 14 * 86_400_000);
    assert_eq!(exp.as_secs_trunc(), TimestampSec::new(3_600 + 14 * 86_400));

    let domain = EdgeXEip712Domain::mainnet();
    let signer = StubL2Signer;
    let base = OrderBaseParams::new(
      Nonce::new(42),
      signer.signer_address(),
      AccountId::new(729_074_578_726_322_703),
      exp.as_secs_trunc(),
    );
    let limit = Eip712SignPayload::LimitOrder(Box::new(LimitOrderSignParams::new(
      base,
      100_000_000,
      450_000_000,
      202_500,
      30_000_001,
      1_000,
      true,
      HexData::from_static("0x0000000000000000000000000000000000000000000000000000000000000000"),
      0,
    )));
    assert_eq!(limit.primary_type(), "LimitOrderParams");
    let sig = sign_l2_payload(&signer, &domain, &limit).unwrap();
    assert_eq!(sig.as_str(), "0xabcdef0123456789");

    let mm = Eip712SignPayload::SetMarginPreference(SetMarginPreferenceSignParams::new(
      AccountId::new(1),
      30_000_001,
      MarginMode::Isolated,
      Nonce::new(1),
      signer.signer_address(),
    ));
    assert_eq!(mm.primary_type(), "SetMarginPreferenceParams");

    let xfer = Eip712SignPayload::Transfer(TransferSignParams::new(
      AccountId::new(1),
      AccountId::new(2),
      1_000,
      5_000_000,
      Nonce::new(2),
      exp.as_secs_trunc(),
      signer.signer_address(),
    ));
    assert_eq!(xfer.primary_type(), "TransferParams");

    let wd = Eip712SignPayload::Withdrawal(WithdrawalSignParams::new(
      AccountId::new(1),
      EvmAddress::from_static(EvmAddress::ZERO_STR),
      10_000_000,
      1_000_000,
      Nonce::new(3),
      exp.as_secs_trunc(),
      signer.signer_address(),
    ));
    assert_eq!(wd.primary_type(), "WithdrawalParams");

    let bad_domain = EdgeXEip712Domain::new(
      Utf8Bytes::from_static("EdgeX"),
      Utf8Bytes::from_static("1"),
      3_343,
      EvmAddress::from_static("0xnot-valid"),
    );
    assert!(
      sign_l2_payload(&signer, &bad_domain, &mm)
        .unwrap_err()
        .is_invalid_evm_address()
    );
  }

  #[test]
  fn rate_limit_budget_and_empty_l2_book() {
    let mut budget = RateLimitBudget::default_rest();
    assert_eq!(budget.remaining(0), 1_200);
    budget.try_acquire(100, 10).unwrap();
    assert_eq!(budget.used(100), 10);
    let hdrs = RateLimitHeaders::parse([
      ("x-ratelimit-limit", "2000"),
      ("x-ratelimit-remaining", "1950"),
      ("x-ratelimit-reset", "30"),
    ]);
    budget.sync_from_headers(1_000, &hdrs);
    assert_eq!(budget.config().max_weight(), 2_000);
    assert_eq!(budget.remaining(1_000), 1_950);

    let blocked = RateLimitHeaders::parse([("retry-after", "4")]);
    budget.sync_from_headers(2_000, &blocked);
    assert_eq!(budget.retry_after(2_000, 1), Some(Duration::from_secs(4)));

    let mut book = L2BookState::new(ContractId::new(30_000_001));
    assert_eq!(book.contract_id(), ContractId::new(30_000_001));
    assert!(!book.is_synced());
    assert_eq!(book.best_bid(), None);
    book.clear();
    assert!(book.book().is_empty());
  }

  #[test]
  fn alloc_endpoints_auth_signers_and_rate_limit_complete() {
    struct EmptySigSigner;
    impl EdgeXTransportSigner for EmptySigSigner {
      fn api_key(&self) -> &str {
        "k"
      }
      fn passphrase(&self) -> &str {
        "p"
      }
      fn sign_hmac_sha256(
        &self,
        _request: &TransportSignRequest,
      ) -> Result<Utf8Bytes, SigningError> {
        Ok(Utf8Bytes::new())
      }
    }

    struct BadHexL2Signer;
    impl EdgeXL2Signer for BadHexL2Signer {
      fn signer_address(&self) -> EvmAddress {
        EvmAddress::from_static(EvmAddress::ZERO_STR)
      }
      fn sign_eip712(
        &self,
        _domain: &EdgeXEip712Domain,
        _payload: &Eip712SignPayload,
      ) -> Result<HexData, SigningError> {
        Ok(HexData::from_static("0xzz"))
      }
    }

    // EndpointOptions::default, Endpoints::default, endpoint_for WebSocket hosts.
    let def_opts = EndpointOptions::default();
    assert_eq!(def_opts.environment(), Environment::Mainnet);
    let def_ep = Endpoints::default();
    assert_eq!(
      def_ep.endpoint_for(EndpointHost::PublicWs).as_str(),
      def_ep.public_ws_url()
    );
    assert_eq!(
      def_ep.endpoint_for(EndpointHost::PrivateWs).as_str(),
      Environment::Mainnet.private_ws_url()
    );

    // TransportSignRequest accessors & split_and_sort_query_params empty query edge case.
    let (empty_q_uri, empty_q_params) = split_and_sort_query_params("/api/v2/test?");
    assert_eq!(empty_q_uri, "/api/v2/test");
    assert!(empty_q_params.is_empty());

    let req = build_transport_sign_request_get(
      TimestampMs::new(1_000),
      HttpMethod::Get,
      "/api/v2/test?b=2&a=1",
    );
    assert_eq!(req.method(), HttpMethod::Get);
    assert_eq!(req.request_uri(), "/api/v2/test");
    assert_eq!(req.sorted_params(), "a=1&b=2");

    assert!(
      sign_transport_request(&EmptySigSigner, &req)
        .unwrap_err()
        .is_signer_failed()
    );

    let mm = Eip712SignPayload::SetMarginPreference(SetMarginPreferenceSignParams::new(
      AccountId::new(1),
      30_000_001,
      MarginMode::Cross,
      Nonce::new(1),
      EvmAddress::from_static(EvmAddress::ZERO_STR),
    ));
    assert!(
      sign_l2_payload(&BadHexL2Signer, &EdgeXEip712Domain::mainnet(), &mm)
        .unwrap_err()
        .is_invalid_hex_data()
    );

    // RateLimitBudget::default, can_acquire, and ms/sec epoch x-ratelimit-reset branches.
    let mut budget = RateLimitBudget::default();
    assert!(budget.can_acquire(0, 10));
    let ms_reset = RateLimitHeaders::parse([
      ("x-ratelimit-remaining", "500"),
      ("x-ratelimit-reset", "1797304300000"),
    ]);
    budget.sync_from_headers(1_000, &ms_reset);
    assert_eq!(budget.remaining(1_000), 500);

    let sec_reset = RateLimitHeaders::parse([
      ("x-ratelimit-remaining", "400"),
      ("x-ratelimit-reset", "1797304300"),
    ]);
    budget.sync_from_headers(1_000, &sec_reset);
    assert_eq!(budget.remaining(1_000), 400);
  }
}

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
mod serde_tests {
  use std::format;

  use edgecurl_types::{
    AccountId, ClientOrderId, ClientTransferId, CoinId, ContractId, Decimal, DepthLevel,
    EvmAddress, HexData, KlineInterval, KlinePriceType, MarginMode, Nonce, OrderId, OrderSide,
    OrderType, PageOffset, ResponseCode, ThinVec, TimeInForce, TimestampMs, TransactionId,
    TransferId, TransferReason,
    rest::{
      private::{
        account::{SetMarginModeRequest, UpdateLeverageRequest},
        asset::{
          AssetFlowAttemptRequest, GetDepositDataRequest, SubmitAssetFlowRequest,
          UnifiedAssetAttempt,
        },
        order::{
          CancelAllOrderRequest, CancelOrderByClientOrderIdRequest, CancelOrderByIdRequest,
          CreateOrderRequest, MaxCreateOrderSizeRequest,
        },
        transfer::{TransferRequest, WithdrawRequest},
      },
      quote::OrderBook,
    },
    ws::WsChannel,
  };
  use tidecurl_utils::{HttpMethod, JsonCodec, SerdeJson};

  use crate::{
    AuthRequirement, BookApplyOutcome, DecodeError, EdgeXEip712Domain, EndpointHost, Endpoints,
    HttpOperation, L2BookState, WsOutbound, WsPrivateEvent, WsPrivateSession, WsProtocolError,
    WsPublicEvent, WsPublicSession, WsSessionConfig,
    auth::{build_transport_sign_request_post, canonicalize_post_body_params},
    http::{
      account::{
        GetAccountAsset, GetAccountAssetSnapshotPage, GetAccountById, GetAccountDeleverageLight,
        GetAccountPage, GetCollateralByCoinId, GetCollateralTransactionById,
        GetCollateralTransactionPage, GetPositionByContractId, GetPositionOrders,
        GetPositionTermPage, GetPositionTransactionById, GetPositionTransactionPage,
        PostSetMarginMode, PostUpdateLeverageSetting,
      },
      asset::{PostGetDepositData, PostGetEip712Data, PostGetFeeByAssetFlow, PostSubmitAssetFlow},
      order::{
        GetActiveOrderPage, GetHistoryOrderFillTransactionPage, GetHistoryOrderPage,
        GetOrderByClientOrderId, GetOrderById, PostCancelAllOrder, PostCancelOrderByClientOrderId,
        PostCancelOrderById, PostCreateOrder, PostGetMaxCreateOrderSize,
      },
      public::{
        GetDepth, GetFundingRatePage, GetKline, GetLatestFundingRate, GetMarketStatus, GetMetaData,
        GetMultiContractKline, GetServerTime, GetTicker,
      },
      transfer::{
        GetAvailableWithdrawAmount, GetBatchTransferOutAvailableAmount, GetTransferInById,
        GetTransferInPage, GetTransferOutAvailableAmount, GetTransferOutById, GetTransferOutPage,
        PostCreateCrossWithdraw, PostCreateFastWithdraw, PostCreateNormalWithdraw,
        PostCreateTransferOut,
      },
    },
    ws::HeartbeatConfig,
  };

  #[test]
  fn post_body_canonicalization_and_encoded_request_signing() {
    let codec = SerdeJson;
    let sorted = canonicalize_post_body_params(
      br#"{"size":"0.01","accountId":"123","unused":null,"contractId":"30000001","reduceOnly":false}"#,
      &codec,
    )
    .unwrap();
    assert_eq!(
      sorted,
      "accountId=123&contractId=30000001&reduceOnly=false&size=0.01"
    );

    let sign_req = build_transport_sign_request_post(
      TimestampMs::new(1_773_302_047_172),
      HttpMethod::Post,
      "/api/v2/private/account/updateLeverageSetting",
      br#"{"leverage":"20","contractId":"30000001","accountId":"123"}"#,
      &codec,
    )
    .unwrap();
    assert_eq!(
      sign_req.canonical_message(),
      "1773302047172POST/api/v2/private/account/updateLeverageSettingaccountId=123&contractId=30000001&leverage=20"
    );

    // Non-object JSON body rejected.
    assert!(
      canonicalize_post_body_params(b"[1,2,3]", &codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
  }

  #[test]
  fn public_rest_operations_and_live_fixtures() {
    let codec = SerdeJson;
    let ep = Endpoints::mainnet();
    let cid = ContractId::new(30_000_001);

    let st_req = GetServerTime::new().encode(&codec).unwrap();
    assert_eq!(st_req.host(), EndpointHost::PerpsRest);
    assert_eq!(st_req.method(), HttpMethod::Get);
    assert!(!st_req.requires_hmac());
    assert_eq!(
      st_req.resolve_url(&ep).as_str(),
      "https://edgex-prod-v2.edgex.exchange/api/v2/public/meta/getServerTime"
    );
    let st = GetServerTime::new()
      .decode(
        200,
        br#"{"code":"SUCCESS","data":{"timeMillis":"1797304285430"},"errorParam":null,"msg":null,"requestTime":"1797304285430","responseTime":"1797304285430","traceId":""}"#,
        &codec,
      )
      .unwrap();
    assert_eq!(st.time_millis(), TimestampMs::new(1_797_304_285_430));

    // MetaData -> EdgeXEip712Domain::from_global_config
    let meta_body = br#"{"code":"SUCCESS","data":{"global":{"appEnv":"mainnet","appName":"edgeX","appOnlySignOn":"https://pro.edgex.exchange","chainId":"0xd0f","collateralCoinId":"1000","contractAddress":"0xeeb3fb05cca17745cbdf193a9b16537efb68fac8","nativeChainId":"3343"},"coinList":[],"contractList":[]},"errorParam":null,"msg":null,"requestTime":"1797304286064","responseTime":"1797304286067","traceId":""}"#;
    let meta = GetMetaData::new().decode(200, meta_body, &codec).unwrap();
    let domain = EdgeXEip712Domain::from_global_config(meta.global()).unwrap();
    assert_eq!(domain.chain_id(), 3_343);
    assert_eq!(
      domain.verifying_contract().as_str(),
      "0xeeb3fb05cca17745cbdf193a9b16537efb68fac8"
    );

    assert_eq!(
      GetTicker::new(cid).encode(&codec).unwrap().path_and_query(),
      "/api/v2/public/quote/getTicker?contractId=30000001"
    );
    assert_eq!(
      GetDepth::new(cid, DepthLevel::L15)
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/api/v2/public/quote/getDepth?contractId=30000001&level=15"
    );

    let kline_op = GetKline::new(cid, KlinePriceType::LastPrice, KlineInterval::Minute1, 50)
      .with_offset_data(PageOffset::from_static("cur1"));
    assert_eq!(
      kline_op.encode(&codec).unwrap().path_and_query(),
      "/api/v2/public/quote/getKline?contractId=30000001&priceType=LAST_PRICE&klineType=MINUTE_1&size=50&offsetData=cur1"
    );
    assert!(
      GetKline::new(cid, KlinePriceType::LastPrice, KlineInterval::Minute1, 0)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );

    let multi_op = GetMultiContractKline::new(
      ThinVec::from([cid, ContractId::new(30_000_002)]),
      KlinePriceType::OraclePrice,
      KlineInterval::Hour1,
      10,
    );
    assert_eq!(
      multi_op.encode(&codec).unwrap().path_and_query(),
      "/api/v2/public/quote/getMultiContractKline?contractIdList=30000001%2C30000002&priceType=ORACLE_PRICE&klineType=HOUR_1&size=10"
    );

    let status_op = GetMarketStatus::new();
    assert_eq!(
      status_op.encode(&codec).unwrap().path_and_query(),
      "/api/v2/public/quote/getMarketStatus"
    );
    let status = status_op
      .decode(
        200,
        br#"{"code":"SUCCESS","data":{"contractId":0,"force":false,"limitHighPrice":"0","limitLowPrice":"0","markPrice":"0","status":true},"errorParam":null,"msg":null,"requestTime":"1797304290330","responseTime":"1797304290330","traceId":""}"#,
        &codec,
      )
      .unwrap();
    assert!(status.status());

    assert_eq!(
      GetLatestFundingRate::new(cid)
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/api/v2/public/funding/getLatestFundingRate?contractId=30000001"
    );
    let funding_page_op =
      GetFundingRatePage::new(cid, 25).with_filter_settlement_funding_rate(true);
    assert_eq!(
      funding_page_op.encode(&codec).unwrap().path_and_query(),
      "/api/v2/public/funding/getFundingRatePage?contractId=30000001&size=25&filterSettlementFundingRate=true"
    );

    // Structured API error decoding (SIGNATURE_ERROR, RATE_LIMIT_EXCEEDED, 502 raw).
    let auth_err = GetServerTime::new()
      .decode(
        401,
        br#"{"code":"SIGNATURE_ERROR","data":null,"errorParam":null,"msg":"invalid hmac","requestTime":"1","responseTime":"2","traceId":"tr-1"}"#,
        &codec,
      )
      .unwrap_err();
    match auth_err {
      DecodeError::Api(api) => {
        assert!(api.is_auth_error());
        assert_eq!(api.code(), &ResponseCode::SignatureError);
        assert_eq!(api.msg(), Some("invalid hmac"));
        assert_eq!(api.trace_id(), Some("tr-1"));
      }
      other => panic!("expected DecodeError::Api, got {other:?}"),
    }

    let rate_err = GetServerTime::new()
      .decode(
        200,
        br#"{"code":"RATE_LIMIT_EXCEEDED","data":null,"errorParam":null,"msg":"slow down"}"#,
        &codec,
      )
      .unwrap_err();
    match rate_err {
      DecodeError::Api(api) => assert!(api.is_rate_limit()),
      other => panic!("expected DecodeError::Api, got {other:?}"),
    }

    assert!(
      GetServerTime::new()
        .decode(502, b"Bad Gateway", &codec)
        .unwrap_err()
        .is_http_status()
    );
  }

  #[test]
  fn private_account_order_transfer_and_spot_asset_operations() {
    let codec = SerdeJson;
    let ep = Endpoints::mainnet();
    let aid = AccountId::new(729_074_578_726_322_703);
    let cid = ContractId::new(30_000_001);
    let usdc = CoinId::new(1_000);
    let ts = TimestampMs::new(1_773_302_047_172);

    // Private account GET queries + to_transport_sign_request.
    let acct_req = GetAccountAsset::new(aid).encode(&codec).unwrap();
    assert!(acct_req.requires_hmac());
    assert!(!acct_req.requires_l2_signature());
    let acct_sign = acct_req.to_transport_sign_request(ts, &codec).unwrap();
    assert_eq!(
      acct_sign.canonical_message(),
      "1773302047172GET/api/v2/private/account/getAccountAssetaccountId=729074578726322703"
    );

    for req in [
      GetAccountAssetSnapshotPage::new(aid, 10)
        .with_coin_id(usdc)
        .encode(&codec)
        .unwrap(),
      GetAccountById::new(aid).encode(&codec).unwrap(),
      GetAccountDeleverageLight::new(aid).encode(&codec).unwrap(),
      GetAccountPage::new(10).encode(&codec).unwrap(),
      GetCollateralByCoinId::new(aid, ThinVec::from([usdc]))
        .encode(&codec)
        .unwrap(),
      GetCollateralTransactionById::new(aid, ThinVec::from([TransactionId::new(1)]))
        .encode(&codec)
        .unwrap(),
      GetCollateralTransactionPage::new(aid, 20)
        .encode(&codec)
        .unwrap(),
      GetPositionByContractId::new(aid, ThinVec::from([cid]))
        .encode(&codec)
        .unwrap(),
      GetPositionOrders::new(aid, cid, 1, 20)
        .encode(&codec)
        .unwrap(),
      GetPositionTermPage::new(aid, 10).encode(&codec).unwrap(),
      GetPositionTransactionById::new(aid, ThinVec::from([TransactionId::new(2)]))
        .encode(&codec)
        .unwrap(),
      GetPositionTransactionPage::new(aid, 10)
        .encode(&codec)
        .unwrap(),
      GetActiveOrderPage::new(aid, 20).encode(&codec).unwrap(),
      GetHistoryOrderPage::new(aid, 20).encode(&codec).unwrap(),
      GetHistoryOrderFillTransactionPage::new(aid, 20)
        .encode(&codec)
        .unwrap(),
      GetOrderById::new(aid, ThinVec::from([OrderId::new(9)]))
        .encode(&codec)
        .unwrap(),
      GetOrderByClientOrderId::new(aid, ThinVec::from([ClientOrderId::from_static("cl-1")]))
        .encode(&codec)
        .unwrap(),
      GetTransferOutAvailableAmount::new(aid, usdc)
        .encode(&codec)
        .unwrap(),
      GetBatchTransferOutAvailableAmount::new(ThinVec::from([aid]), usdc)
        .encode(&codec)
        .unwrap(),
      GetTransferInById::new(aid, ThinVec::from([TransferId::new(5)]))
        .encode(&codec)
        .unwrap(),
      GetTransferInPage::new(aid, 10).encode(&codec).unwrap(),
      GetTransferOutById::new(aid, ThinVec::from([TransferId::new(6)]))
        .encode(&codec)
        .unwrap(),
      GetTransferOutPage::new(aid, 10).encode(&codec).unwrap(),
      GetAvailableWithdrawAmount::new(aid, usdc)
        .encode(&codec)
        .unwrap(),
    ] {
      assert_eq!(req.host(), EndpointHost::PerpsRest);
      assert_eq!(req.method(), HttpMethod::Get);
      assert_eq!(req.auth(), AuthRequirement::TransportHmac);
    }

    // Account POST mutations (leverage + EIP-712 setMarginMode).
    let lev_op =
      PostUpdateLeverageSetting::new(UpdateLeverageRequest::new(aid, cid, Decimal::from(20_u32)));
    let lev_req = lev_op.encode(&codec).unwrap();
    assert_eq!(lev_req.auth(), AuthRequirement::TransportHmac);
    lev_op
      .decode(200, br#"{"code":"SUCCESS","data":null}"#, &codec)
      .unwrap();

    let mm_op = PostSetMarginMode::new(SetMarginModeRequest::new(
      aid,
      cid,
      MarginMode::Isolated,
      Nonce::new(11),
      TimestampMs::new(1_798_500_000_000),
      EvmAddress::from_static(EvmAddress::ZERO_STR),
      HexData::from_static("0xdeadbeef"),
    ));
    let mm_req = mm_op.encode(&codec).unwrap();
    assert!(mm_req.requires_l2_signature());
    assert!(mm_req.to_transport_sign_request(ts, &codec).is_ok());

    // Order POST operations.
    let create_op = PostCreateOrder::new(CreateOrderRequest::new(
      aid,
      cid,
      OrderSide::Buy,
      Decimal::from_str_exact("0.01").unwrap(),
      Decimal::from(45_000_u32),
      ClientOrderId::from_static("cl-1"),
      OrderType::Limit,
      TimeInForce::PostOnly,
      Nonce::new(987_654),
      Decimal::from_str_exact("450.0").unwrap(),
      Decimal::from_str_exact("0.01").unwrap(),
      Decimal::from_str_exact("0.2025").unwrap(),
      TimestampMs::new(1_798_500_000_000),
      HexData::from_static("0x1234abcd"),
    ));
    let create_req = create_op.encode(&codec).unwrap();
    assert!(create_req.requires_l2_signature());
    let created = create_op
      .decode(
        200,
        br#"{"code":"SUCCESS","data":{"orderId":"729107150223180559"}}"#,
        &codec,
      )
      .unwrap();
    assert_eq!(created.order_id(), OrderId::new(729_107_150_223_180_559));

    assert_eq!(
      PostCancelOrderById::new(CancelOrderByIdRequest::new(
        aid,
        ThinVec::from([OrderId::new(1)])
      ))
      .encode(&codec)
      .unwrap()
      .path_and_query(),
      "/api/v2/private/order/cancelOrderById"
    );
    assert_eq!(
      PostCancelOrderByClientOrderId::new(CancelOrderByClientOrderIdRequest::new(
        aid,
        ThinVec::from([ClientOrderId::from_static("cl-1")])
      ))
      .encode(&codec)
      .unwrap()
      .path_and_query(),
      "/api/v2/private/order/cancelOrderByClientOrderId"
    );
    assert_eq!(
      PostCancelAllOrder::new(CancelAllOrderRequest::new(aid))
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/api/v2/private/order/cancelAllOrder"
    );
    assert_eq!(
      PostGetMaxCreateOrderSize::new(MaxCreateOrderSizeRequest::new(aid, cid))
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/api/v2/private/order/getMaxCreateOrderSize"
    );

    // Transfer & withdrawal POST operations.
    let xfer_req = TransferRequest::new(
      aid,
      usdc,
      Decimal::from(5_u32),
      AccountId::new(2),
      ClientTransferId::from_static("tx-1"),
      TransferReason::UserTransfer,
      Nonce::new(77),
      TimestampMs::new(1_798_500_000_000),
      HexData::from_static("0xabcd"),
    );
    assert!(
      PostCreateTransferOut::new(xfer_req)
        .encode(&codec)
        .unwrap()
        .requires_l2_signature()
    );

    let wd_req = WithdrawRequest::new(
      aid,
      usdc,
      Decimal::from(10_u32),
      EvmAddress::from_static(EvmAddress::ZERO_STR),
      ClientTransferId::from_static("wd-1"),
      Nonce::new(88),
      TimestampMs::new(1_798_500_000_000),
      HexData::from_static("0xabcd"),
    );
    for req in [
      PostCreateNormalWithdraw::new(wd_req.clone())
        .encode(&codec)
        .unwrap(),
      PostCreateFastWithdraw::new(wd_req.clone())
        .encode(&codec)
        .unwrap(),
      PostCreateCrossWithdraw::new(wd_req).encode(&codec).unwrap(),
    ] {
      assert!(req.requires_l2_signature());
    }

    // Unified Asset / Spot API operations route to `EndpointHost::SpotRest` (`spot.edgex.exchange`)!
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
    let fee_req = PostGetFeeByAssetFlow::new(AssetFlowAttemptRequest::new(attempt.clone()))
      .encode(&codec)
      .unwrap();
    assert_eq!(fee_req.host(), EndpointHost::SpotRest);
    assert_eq!(
      fee_req.resolve_url(&ep).as_str(),
      "https://spot.edgex.exchange/api/v1/private/unified-asset/getFeeByAssetFlow"
    );
    assert_eq!(
      PostGetEip712Data::new(AssetFlowAttemptRequest::new(attempt.clone()))
        .encode(&codec)
        .unwrap()
        .host(),
      EndpointHost::SpotRest
    );
    assert_eq!(
      PostGetDepositData::new(GetDepositDataRequest::new(attempt.clone()))
        .encode(&codec)
        .unwrap()
        .host(),
      EndpointHost::SpotRest
    );
    let submit_req = PostSubmitAssetFlow::new(SubmitAssetFlowRequest::new(
      attempt,
      HexData::from_static("0xdeadbeef"),
    ))
    .encode(&codec)
    .unwrap();
    assert_eq!(submit_req.host(), EndpointHost::SpotRest);
    assert!(submit_req.requires_l2_signature());
  }

  #[test]
  fn l2_book_snapshot_deltas_and_resync() {
    let codec = SerdeJson;
    let cid = ContractId::new(30_000_001);
    let mut book = L2BookState::new(cid);

    let delta_early: OrderBook = codec
      .decode_slice(br#"{"asks":[{"price":"45339.9","size":"0"}],"bids":[],"contractId":"30000001","depthType":"CHANGED","endVersion":"101","level":15,"startVersion":"101"}"#)
      .unwrap();
    assert_eq!(
      book.apply_order_book(&delta_early),
      BookApplyOutcome::NeedsResync
    );

    let snap: OrderBook = codec
      .decode_slice(br#"{"asks":[{"price":"45339.9","size":"1.2"},{"price":"45340.0","size":"2.0"}],"bids":[{"price":"45339.2","size":"1.5"},{"price":"45339.1","size":"3.0"}],"contractId":"30000001","depthType":"SNAPSHOT","endVersion":"100","level":15,"startVersion":"95"}"#)
      .unwrap();
    assert_eq!(
      book.apply_order_book(&snap),
      BookApplyOutcome::AppliedSnapshot
    );
    assert!(book.is_synced());
    assert_eq!(book.last_version(), Some(100));
    assert_eq!(
      book.best_ask(),
      Some((
        Decimal::from_str_exact("45339.9").unwrap(),
        Decimal::from_str_exact("1.2").unwrap()
      ))
    );

    // Apply contiguous delta removing best ask `45339.9` (`size: "0"`).
    assert_eq!(
      book.apply_order_book(&delta_early),
      BookApplyOutcome::AppliedDelta
    );
    assert_eq!(book.last_version(), Some(101));
    assert_eq!(
      book.best_ask(),
      Some((
        Decimal::from_str_exact("45340.0").unwrap(),
        Decimal::from_str_exact("2.0").unwrap()
      ))
    );
    assert!(book.mid_price().is_some());
    assert!(book.spread().is_some());
    assert_eq!(book.top_bids(2).len(), 2);
    assert_eq!(book.top_asks(1).len(), 1);

    // Stale delta ignored.
    assert_eq!(
      book.apply_order_book(&delta_early),
      BookApplyOutcome::IgnoredStale
    );

    // Other contract ignored.
    let other: OrderBook = codec
      .decode_slice(br#"{"asks":[],"bids":[],"contractId":"30000002","depthType":"SNAPSHOT","endVersion":"1","level":15,"startVersion":"1"}"#)
      .unwrap();
    assert_eq!(
      book.apply_order_book(&other),
      BookApplyOutcome::IgnoredOther
    );

    // Version gap triggers NeedsResync and marks unsynced.
    let gap: OrderBook = codec
      .decode_slice(br#"{"asks":[],"bids":[],"contractId":"30000001","depthType":"CHANGED","endVersion":"110","level":15,"startVersion":"105"}"#)
      .unwrap();
    assert_eq!(book.apply_order_book(&gap), BookApplyOutcome::NeedsResync);
    assert!(!book.is_synced());
  }

  #[test]
  fn public_and_private_ws_session_state_machines() {
    let codec = SerdeJson;
    let cfg = WsSessionConfig::new().with_heartbeat(
      HeartbeatConfig::new()
        .with_ping_interval_ms(20_000)
        .with_pong_timeout_ms(10_000),
    );
    let cid = ContractId::new(30_000_001);

    // --- Public WS (/api/v1/public/ws) ---
    let mut pub_ws = WsPublicSession::new(cfg);
    assert!(
      pub_ws
        .subscribe_channel(WsChannel::depth(cid, DepthLevel::L15), &codec)
        .unwrap()
    );
    assert!(
      !pub_ws
        .subscribe_channel(WsChannel::depth(cid, DepthLevel::L15), &codec)
        .unwrap()
    );
    assert!(pub_ws.poll_outbound().is_none());

    pub_ws.on_connected(1_000, &codec).unwrap();
    assert!(pub_ws.is_connected());
    assert_eq!(pub_ws.poll_event(), Some(WsPublicEvent::TransportConnected));
    match pub_ws.poll_outbound().unwrap() {
      WsOutbound::SendText(txt) => {
        assert_eq!(
          txt.as_str(),
          r#"{"type":"subscribe","channel":"depth.30000001.15"}"#
        );
      }
      other => panic!("expected subscribe text frame, got {other:?}"),
    }

    pub_ws
      .on_text_frame(1_100, r#"{"sid":"sid-pub-1","type":"connected"}"#, &codec)
      .unwrap();
    assert_eq!(pub_ws.session_id().unwrap().as_str(), "sid-pub-1");
    assert!(pub_ws.poll_event().unwrap().is_connected());

    pub_ws
      .on_text_frame(
        1_200,
        r#"{"type":"subscribed","channel":"depth.30000001.15"}"#,
        &codec,
      )
      .unwrap();
    assert_eq!(pub_ws.confirmed_channels().len(), 1);
    assert!(pub_ws.poll_event().unwrap().is_subscribed());

    // Server application ping automatically enqueues exact matching pong!
    pub_ws
      .on_text_frame(1_300, r#"{"type":"ping","time":"1797304299999"}"#, &codec)
      .unwrap();
    match pub_ws.poll_outbound().unwrap() {
      WsOutbound::SendText(txt) => {
        assert_eq!(txt.as_str(), r#"{"type":"pong","time":"1797304299999"}"#);
      }
      other => panic!("expected pong text frame, got {other:?}"),
    }
    assert!(pub_ws.poll_event().unwrap().is_server_ping());

    // Quote event push.
    pub_ws
      .on_text_frame(
        1_400,
        r#"{"type":"quote-event","channel":"depth.30000001.15","content":{"channel":"depth.30000001.15","dataType":"Snapshot","data":[{"asks":[{"price":"45340.0","size":"1.0"}],"bids":[{"price":"45339.0","size":"1.0"}],"contractId":"30000001","depthType":"SNAPSHOT","endVersion":"100","level":15,"startVersion":"99"}]}}"#,
        &codec,
      )
      .unwrap();
    assert!(pub_ws.poll_event().unwrap().is_quote_event());

    // Heartbeat tick -> client ping -> server pong -> next missed pong -> Reconnect.
    pub_ws.on_tick(21_400);
    match pub_ws.poll_outbound().unwrap() {
      WsOutbound::SendText(txt) => {
        assert_eq!(txt.as_str(), r#"{"type":"ping","time":"21400"}"#);
      }
      other => panic!("expected client ping, got {other:?}"),
    }
    pub_ws
      .on_text_frame(21_500, r#"{"type":"pong","time":"21400"}"#, &codec)
      .unwrap();
    assert!(pub_ws.poll_event().unwrap().is_pong());
    pub_ws.on_tick(41_500);
    assert!(pub_ws.poll_outbound().unwrap().is_send_text());
    pub_ws.on_tick(51_500);
    assert_eq!(pub_ws.poll_outbound(), Some(WsOutbound::Reconnect));

    // Error frame maps to WsProtocolError::ServerError.
    let err = pub_ws
      .on_text_frame(
        51_600,
        r#"{"type":"error","code":"INVALID_PARAMETER","msg":"bad channel"}"#,
        &codec,
      )
      .unwrap_err();
    assert!(err.is_server_error());
    assert!(format!("{err}").contains("bad channel"));

    assert!(
      pub_ws
        .unsubscribe_channel(WsChannel::depth(cid, DepthLevel::L15), &codec)
        .unwrap()
    );
    assert!(pub_ws.poll_outbound().unwrap().is_send_text());
    pub_ws.on_disconnected();
    assert!(!pub_ws.is_connected());

    // --- Private WS (/api/v1/private/ws) ---
    let mut priv_ws = WsPrivateSession::new(cfg);
    priv_ws.on_connected(1_000);
    assert_eq!(
      priv_ws.poll_event(),
      Some(WsPrivateEvent::TransportConnected)
    );
    priv_ws
      .on_text_frame(
        1_100,
        r#"{"type":"connected","sid":"sid-priv-1","time":"1797304285430"}"#,
        &codec,
      )
      .unwrap();
    assert_eq!(priv_ws.session_id().unwrap().as_str(), "sid-priv-1");
    assert!(priv_ws.poll_event().unwrap().is_connected());

    // Snapshot with broken `content.accountId: 0` extracts authoritative account ID from `data.account[0]`.
    priv_ws
      .on_text_frame(
        1_200,
        r#"{"type":"trade-event","content":{"event":"Snapshot","version":10,"time":1797304286000,"accountId":0,"data":{"account":[{"id":"729074578726322703","status":"NORMAL"}]}}}"#,
        &codec,
      )
      .unwrap();
    assert_eq!(
      priv_ws.observed_account_id(),
      Some(AccountId::new(729_074_578_726_322_703))
    );
    assert_eq!(priv_ws.last_version(), Some(10));
    assert!(priv_ws.poll_event().unwrap().is_trade_event());

    // Contiguous version 11 -> no gap.
    priv_ws
      .on_text_frame(
        1_300,
        r#"{"type":"trade-event","content":{"event":"ORDER_UPDATE","version":11,"time":1797304287000,"accountId":0,"data":{}}}"#,
        &codec,
      )
      .unwrap();
    assert_eq!(priv_ws.last_version(), Some(11));
    assert!(priv_ws.poll_event().unwrap().is_trade_event());

    // Jump to version 14 -> emits VersionGap(expected=12, received=14) then TradeEvent.
    priv_ws
      .on_text_frame(
        1_400,
        r#"{"type":"trade-event","content":{"event":"ORDER_UPDATE","version":14,"time":1797304288000,"accountId":0,"data":{}}}"#,
        &codec,
      )
      .unwrap();
    assert!(priv_ws.poll_event().unwrap().is_version_gap());
    assert!(priv_ws.poll_event().unwrap().is_trade_event());

    // Regression to version 12 -> emits VersionRegression then TradeEvent.
    priv_ws
      .on_text_frame(
        1_500,
        r#"{"type":"trade-event","content":{"event":"ORDER_UPDATE","version":12,"time":1797304289000,"accountId":0,"data":{}}}"#,
        &codec,
      )
      .unwrap();
    match priv_ws.poll_event().unwrap() {
      WsPrivateEvent::VersionRegression(reg) => {
        assert_eq!(reg.previous(), 14);
        assert_eq!(reg.received(), 12);
      }
      other => panic!("expected VersionRegression, got {other:?}"),
    }
    assert!(priv_ws.poll_event().unwrap().is_trade_event());

    // Private server ping -> auto-enqueues matching pong.
    priv_ws
      .on_text_frame(1_600, r#"{"type":"ping","time":"1797304290000"}"#, &codec)
      .unwrap();
    match priv_ws.poll_outbound().unwrap() {
      WsOutbound::SendText(txt) => {
        assert_eq!(txt.as_str(), r#"{"type":"pong","time":"1797304290000"}"#);
      }
      other => panic!("expected private pong, got {other:?}"),
    }
    assert!(priv_ws.poll_event().unwrap().is_server_ping());

    // Private WS error frame.
    assert!(matches!(
      priv_ws.on_text_frame(
        1_700,
        r#"{"type":"error","code":"SIGNATURE_ERROR","msg":"expired"}"#,
        &codec
      ),
      Err(WsProtocolError::ServerError(_))
    ));

    priv_ws.on_disconnected();
    assert!(!priv_ws.is_connected());
    assert_eq!(priv_ws.last_version(), None);
    assert_eq!(priv_ws.poll_event(), Some(WsPrivateEvent::Disconnected));
  }

  #[test]
  fn auth_canonical_json_eip712_and_operation_decoders_complete() {
    use std::boxed::Box;

    use edgecurl_types::rest::{
      meta::{GlobalConfig, ServerTime},
      private::asset::Eip712TypedDataResponse,
    };

    use crate::{
      Eip712SignPayload,
      http::operation::{decode_edgex_envelope, decode_edgex_response, decode_edgex_void},
    };

    let codec = SerdeJson;

    // Empty body, nested object, arrays with null/bool/i64/u64/escaped string, and unsupported float.
    assert!(
      canonicalize_post_body_params(b"", &codec)
        .unwrap()
        .is_empty()
    );
    let flat = canonicalize_post_body_params(
      br#"{"arr":[1,null,true,"x"],"b":true,"esc":"a\nb","f":false,"neg":-7,"obj":{"z":1,"a":2,"skip":null},"pos":42}"#,
      &codec,
    )
    .unwrap();
    assert_eq!(
      flat,
      "arr=1&&true&x&b=true&esc=a\nb&f=false&neg=-7&obj=a=2&z=1&pos=42"
    );
    assert!(canonicalize_post_body_params(br#"{"flt":1.5}"#, &codec).is_err());

    // EdgeXEip712Domain::from_global_config error branches.
    let no_chain: GlobalConfig = codec
      .decode_slice(
        br#"{"appName":"edgeX","appEnv":"mainnet","appOnlySignOn":"https://pro.edgex.exchange"}"#,
      )
      .unwrap();
    assert!(
      EdgeXEip712Domain::from_global_config(&no_chain)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let no_contract: GlobalConfig = codec
      .decode_slice(br#"{"appName":"edgeX","appEnv":"mainnet","appOnlySignOn":"https://pro.edgex.exchange","chainId":"0xd0f"}"#)
      .unwrap();
    assert!(
      EdgeXEip712Domain::from_global_config(&no_contract)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let bad_contract: GlobalConfig = codec
      .decode_slice(br#"{"appName":"edgeX","appEnv":"mainnet","appOnlySignOn":"https://pro.edgex.exchange","chainId":"0xd0f","contractAddress":"0x1234"}"#)
      .unwrap();
    assert!(
      EdgeXEip712Domain::from_global_config(&bad_contract)
        .unwrap_err()
        .is_invalid_evm_address()
    );

    // Eip712SignPayload::Dynamic::primary_type.
    let dyn_td: Eip712TypedDataResponse = codec
      .decode_slice(br#"{"types":{},"primaryType":"AssetFlowAttempt","domain":{}}"#)
      .unwrap();
    let dyn_payload = Eip712SignPayload::Dynamic(Box::new(dyn_td));
    assert_eq!(dyn_payload.primary_type(), "AssetFlowAttempt");

    // decode_edgex_response MissingData, decode_edgex_envelope, decode_edgex_void error branches.
    assert!(
      decode_edgex_response::<_, ServerTime>(200, br#"{"code":"SUCCESS","data":null}"#, &codec)
        .unwrap_err()
        .is_envelope()
    );
    let ok_env = decode_edgex_envelope::<_, ServerTime>(
      200,
      br#"{"code":"SUCCESS","data":{"timeMillis":"123"}}"#,
      &codec,
    )
    .unwrap();
    assert!(ok_env.is_success());
    assert!(
      decode_edgex_envelope::<_, ServerTime>(502, b"bad gateway", &codec)
        .unwrap_err()
        .is_http_status()
    );
    assert!(
      decode_edgex_envelope::<_, ServerTime>(
        200,
        br#"{"code":"INVALID_PARAMETER","msg":"bad"}"#,
        &codec,
      )
      .unwrap_err()
      .is_api()
    );
    assert!(
      decode_edgex_void(502, b"bad gateway", &codec)
        .unwrap_err()
        .is_http_status()
    );
    assert!(
      decode_edgex_void(200, br#"{"code":"SIGNATURE_ERROR","msg":"bad"}"#, &codec)
        .unwrap_err()
        .is_api()
    );
  }

  #[test]
  fn all_http_operations_validation_builders_and_decode_coverage() {
    let codec = SerdeJson;
    let aid = AccountId::new(729_074_578_726_322_703);
    let aid2 = AccountId::new(729_074_578_726_322_704);
    let cid = ContractId::new(30_000_001);
    let cid2 = ContractId::new(30_000_002);
    let usdc = CoinId::new(1_000);
    let usdt = CoinId::new(1_001);
    let ok_list = br#"{"code":"SUCCESS","data":[]}"#;
    let ok_page = br#"{"code":"SUCCESS","data":{"dataList":[],"nextPageOffsetData":""}}"#;
    let ok_void = br#"{"code":"SUCCESS","data":null}"#;

    // --- public.rs ---
    assert_eq!(
      GetMetaData::new().encode(&codec).unwrap().path_and_query(),
      "/api/v2/public/meta/getMetaData"
    );
    assert!(
      GetTicker::new(cid)
        .decode(200, ok_list, &codec)
        .unwrap()
        .is_empty()
    );
    assert!(
      GetDepth::new(cid, DepthLevel::L15)
        .decode(200, ok_list, &codec)
        .unwrap()
        .is_empty()
    );

    let kline_full = GetKline::new(cid, KlinePriceType::LastPrice, KlineInterval::Minute1, 10)
      .with_offset_data(PageOffset::from_static("c1"))
      .with_filter_begin_kline_time_inclusive(TimestampMs::new(1_000))
      .with_filter_end_kline_time_exclusive(TimestampMs::new(2_000));
    let kline_pq = kline_full.encode(&codec).unwrap();
    assert!(
      kline_pq
        .path_and_query()
        .contains("filterBeginKlineTimeInclusive=1000")
    );
    assert!(
      kline_pq
        .path_and_query()
        .contains("filterEndKlineTimeExclusive=2000")
    );
    assert!(
      kline_full
        .decode(200, ok_page, &codec)
        .unwrap()
        .data_list()
        .is_empty()
    );
    assert!(
      GetKline::new(cid, KlinePriceType::LastPrice, KlineInterval::Minute1, 10)
        .with_filter_begin_kline_time_inclusive(TimestampMs::new(3_000))
        .with_filter_end_kline_time_exclusive(TimestampMs::new(2_000))
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );

    assert!(
      GetMultiContractKline::new(
        ThinVec::empty(),
        KlinePriceType::LastPrice,
        KlineInterval::Hour1,
        10
      )
      .encode(&codec)
      .unwrap_err()
      .is_invalid_parameter()
    );
    assert!(
      GetMultiContractKline::new(
        ThinVec::from([cid]),
        KlinePriceType::LastPrice,
        KlineInterval::Hour1,
        0
      )
      .encode(&codec)
      .unwrap_err()
      .is_invalid_parameter()
    );
    assert!(
      GetMultiContractKline::new(
        ThinVec::from([cid]),
        KlinePriceType::LastPrice,
        KlineInterval::Hour1,
        10
      )
      .decode(200, ok_list, &codec)
      .unwrap()
      .is_empty()
    );

    assert_eq!(
      GetMarketStatus::new()
        .with_contract_id(cid)
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/api/v2/public/quote/getMarketStatus?contractId=30000001"
    );
    assert!(
      GetLatestFundingRate::new(cid)
        .decode(200, ok_list, &codec)
        .unwrap()
        .is_empty()
    );

    assert!(
      GetFundingRatePage::new(cid, 0)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let fr_page = GetFundingRatePage::new(cid, 10)
      .with_offset_data(PageOffset::from_static("f1"))
      .with_filter_settlement_funding_rate(false)
      .with_filter_begin_time_inclusive(TimestampMs::new(100))
      .with_filter_end_time_exclusive(TimestampMs::new(200));
    let fr_pq = fr_page.encode(&codec).unwrap();
    assert!(fr_pq.path_and_query().contains("offsetData=f1"));
    assert!(
      fr_pq
        .path_and_query()
        .contains("filterBeginTimeInclusive=100")
    );
    assert!(
      fr_pq
        .path_and_query()
        .contains("filterEndTimeExclusive=200")
    );
    assert!(
      fr_page
        .decode(200, ok_page, &codec)
        .unwrap()
        .data_list()
        .is_empty()
    );

    // --- account.rs ---
    let _ = GetAccountAsset::new(aid)
      .decode(200, br#"{"code":"SUCCESS","data":{}}"#, &codec)
      .unwrap();

    assert!(
      GetAccountAssetSnapshotPage::new(aid, 0)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let snap_op = GetAccountAssetSnapshotPage::new(aid, 10)
      .with_coin_id(usdc)
      .with_time_tag(1)
      .with_offset_data(PageOffset::from_static("s1"));
    let snap_pq = snap_op.encode(&codec).unwrap();
    assert!(snap_pq.path_and_query().contains("timeTag=1"));
    assert!(snap_pq.path_and_query().contains("offsetData=s1"));
    assert!(
      snap_op
        .decode(200, ok_page, &codec)
        .unwrap()
        .data_list()
        .is_empty()
    );

    assert_eq!(
      GetAccountById::new(aid)
        .decode(200, br#"{"code":"SUCCESS","data":{"id":"1"}}"#, &codec)
        .unwrap()
        .id(),
      AccountId::new(1)
    );
    let _ = GetAccountDeleverageLight::new(aid)
      .decode(200, br#"{"code":"SUCCESS","data":{}}"#, &codec)
      .unwrap();

    assert!(
      GetAccountPage::new(0)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let acc_page = GetAccountPage::new(10).with_offset_data(PageOffset::from_static("a1"));
    assert!(
      acc_page
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("offsetData=a1")
    );
    assert!(
      acc_page
        .decode(200, ok_page, &codec)
        .unwrap()
        .data_list()
        .is_empty()
    );

    let col_multi = GetCollateralByCoinId::new(aid, ThinVec::from([usdc, usdt]));
    assert!(
      col_multi
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("coinIdList=1000%2C1001")
    );
    assert!(
      !GetCollateralByCoinId::new(aid, ThinVec::empty())
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("coinIdList")
    );
    assert!(col_multi.decode(200, ok_list, &codec).unwrap().is_empty());

    assert!(
      GetCollateralTransactionById::new(aid, ThinVec::empty())
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    assert!(
      GetCollateralTransactionById::new(
        aid,
        ThinVec::from([TransactionId::new(1), TransactionId::new(2)])
      )
      .decode(200, ok_list, &codec)
      .unwrap()
      .is_empty()
    );

    assert!(
      GetCollateralTransactionPage::new(aid, 0)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let ctx_page = GetCollateralTransactionPage::new(aid, 10)
      .with_offset_data(PageOffset::from_static("ct1"))
      .with_filter_start_created_time_inclusive(TimestampMs::new(10))
      .with_filter_end_created_time_exclusive(TimestampMs::new(20));
    let ctx_pq = ctx_page.encode(&codec).unwrap();
    assert!(ctx_pq.path_and_query().contains("offsetData=ct1"));
    assert!(
      ctx_pq
        .path_and_query()
        .contains("filterStartCreatedTimeInclusive=10")
    );
    assert!(
      ctx_pq
        .path_and_query()
        .contains("filterEndCreatedTimeExclusive=20")
    );
    assert!(
      ctx_page
        .decode(200, ok_page, &codec)
        .unwrap()
        .data_list()
        .is_empty()
    );

    let pos_multi = GetPositionByContractId::new(aid, ThinVec::from([cid, cid2]));
    assert!(
      pos_multi
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("contractIdList=30000001%2C30000002")
    );
    assert!(
      !GetPositionByContractId::new(aid, ThinVec::empty())
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("contractIdList")
    );
    assert!(pos_multi.decode(200, ok_list, &codec).unwrap().is_empty());

    for bad_po in [
      GetPositionOrders::new(aid, cid, 0, 10),
      GetPositionOrders::new(aid, cid, 1, 0),
      GetPositionOrders::new(aid, cid, 1, 101),
    ] {
      assert!(bad_po.encode(&codec).unwrap_err().is_invalid_parameter());
    }
    assert_eq!(
      GetPositionOrders::new(aid, cid, 1, 20)
        .decode(
          200,
          br#"{"code":"SUCCESS","data":{"page":1,"pageSize":20,"total":0,"orderList":[]}}"#,
          &codec,
        )
        .unwrap()
        .total(),
      0
    );

    assert!(
      GetPositionTermPage::new(aid, 0)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let pt_page = GetPositionTermPage::new(aid, 10).with_offset_data(PageOffset::from_static("p1"));
    assert!(
      pt_page
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("offsetData=p1")
    );
    assert!(
      pt_page
        .decode(200, ok_page, &codec)
        .unwrap()
        .data_list()
        .is_empty()
    );

    assert!(
      GetPositionTransactionById::new(aid, ThinVec::empty())
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    assert!(
      GetPositionTransactionById::new(
        aid,
        ThinVec::from([TransactionId::new(1), TransactionId::new(2)])
      )
      .decode(200, ok_list, &codec)
      .unwrap()
      .is_empty()
    );

    assert!(
      GetPositionTransactionPage::new(aid, 0)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let ptx_page =
      GetPositionTransactionPage::new(aid, 10).with_offset_data(PageOffset::from_static("ptx1"));
    assert!(
      ptx_page
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("offsetData=ptx1")
    );
    assert!(
      ptx_page
        .decode(200, ok_page, &codec)
        .unwrap()
        .data_list()
        .is_empty()
    );

    assert!(
      PostUpdateLeverageSetting::new(UpdateLeverageRequest::new(aid, cid, Decimal::ZERO))
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    assert!(
      PostSetMarginMode::new(SetMarginModeRequest::new(
        aid,
        cid,
        MarginMode::Isolated,
        Nonce::new(1),
        TimestampMs::new(1),
        EvmAddress::from_static("0xbad"),
        HexData::from_static("0xab"),
      ))
      .encode(&codec)
      .unwrap_err()
      .is_invalid_evm_address()
    );
    assert!(
      PostSetMarginMode::new(SetMarginModeRequest::new(
        aid,
        cid,
        MarginMode::Isolated,
        Nonce::new(1),
        TimestampMs::new(1),
        EvmAddress::from_static(EvmAddress::ZERO_STR),
        HexData::from_static("0xzz"),
      ))
      .encode(&codec)
      .unwrap_err()
      .is_invalid_hex_data()
    );
    PostSetMarginMode::new(SetMarginModeRequest::new(
      aid,
      cid,
      MarginMode::Isolated,
      Nonce::new(1),
      TimestampMs::new(1),
      EvmAddress::from_static(EvmAddress::ZERO_STR),
      HexData::from_static("0xab"),
    ))
    .decode(200, ok_void, &codec)
    .unwrap();

    // --- order.rs ---
    let make_order = |size: Decimal, cl_id: &'static str, sig: &'static str| {
      PostCreateOrder::new(CreateOrderRequest::new(
        aid,
        cid,
        OrderSide::Buy,
        size,
        Decimal::from(100_u32),
        ClientOrderId::from_static(cl_id),
        OrderType::Limit,
        TimeInForce::PostOnly,
        Nonce::new(1),
        Decimal::from(100_u32),
        Decimal::ONE,
        Decimal::ONE,
        TimestampMs::new(100),
        HexData::from_static(sig),
      ))
    };
    assert!(
      make_order(Decimal::ZERO, "cl", "0xab")
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    assert!(
      make_order(Decimal::ONE, "", "0xab")
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    assert!(
      make_order(Decimal::ONE, "cl", "0xzz")
        .encode(&codec)
        .unwrap_err()
        .is_invalid_hex_data()
    );

    let ok_cancel = br#"{"code":"SUCCESS","data":{"cancelResultMap":{}}}"#;
    assert!(
      PostCancelOrderById::new(CancelOrderByIdRequest::new(aid, ThinVec::empty()))
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let _ = PostCancelOrderById::new(CancelOrderByIdRequest::new(
      aid,
      ThinVec::from([OrderId::new(1)]),
    ))
    .decode(200, ok_cancel, &codec)
    .unwrap();

    assert!(
      PostCancelOrderByClientOrderId::new(CancelOrderByClientOrderIdRequest::new(
        aid,
        ThinVec::empty()
      ))
      .encode(&codec)
      .unwrap_err()
      .is_invalid_parameter()
    );
    let _ = PostCancelOrderByClientOrderId::new(CancelOrderByClientOrderIdRequest::new(
      aid,
      ThinVec::from([ClientOrderId::from_static("c1")]),
    ))
    .decode(200, ok_cancel, &codec)
    .unwrap();
    let _ = PostCancelAllOrder::new(CancelAllOrderRequest::new(aid))
      .decode(200, ok_cancel, &codec)
      .unwrap();
    let _ = PostGetMaxCreateOrderSize::new(MaxCreateOrderSizeRequest::new(aid, cid))
      .decode(
        200,
        br#"{"code":"SUCCESS","data":{"maxBuySize":"1","maxSellSize":"1","ask1Price":"10","bid1Price":"9"}}"#,
        &codec,
      )
      .unwrap();

    assert!(
      GetActiveOrderPage::new(aid, 0)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let ao_page = GetActiveOrderPage::new(aid, 10).with_offset_data(PageOffset::from_static("o1"));
    assert!(
      ao_page
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("offsetData=o1")
    );
    assert!(
      ao_page
        .decode(200, ok_page, &codec)
        .unwrap()
        .data_list()
        .is_empty()
    );

    assert!(
      GetHistoryOrderPage::new(aid, 0)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let ho_page = GetHistoryOrderPage::new(aid, 10)
      .with_offset_data(PageOffset::from_static("ho1"))
      .with_filter_start_created_time_inclusive(TimestampMs::new(10))
      .with_filter_end_created_time_exclusive(TimestampMs::new(20));
    let ho_pq = ho_page.encode(&codec).unwrap();
    assert!(ho_pq.path_and_query().contains("offsetData=ho1"));
    assert!(
      ho_pq
        .path_and_query()
        .contains("filterStartCreatedTimeInclusive=10")
    );
    assert!(
      ho_pq
        .path_and_query()
        .contains("filterEndCreatedTimeExclusive=20")
    );
    assert!(
      ho_page
        .decode(200, ok_page, &codec)
        .unwrap()
        .data_list()
        .is_empty()
    );

    assert!(
      GetHistoryOrderFillTransactionPage::new(aid, 0)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let fill_page = GetHistoryOrderFillTransactionPage::new(aid, 10)
      .with_offset_data(PageOffset::from_static("fl1"));
    assert!(
      fill_page
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("offsetData=fl1")
    );
    assert!(
      fill_page
        .decode(200, ok_page, &codec)
        .unwrap()
        .data_list()
        .is_empty()
    );

    assert!(
      GetOrderById::new(aid, ThinVec::empty())
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let obi = GetOrderById::new(aid, ThinVec::from([OrderId::new(1), OrderId::new(2)]));
    assert!(
      obi
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("orderIdList=1%2C2")
    );
    assert!(obi.decode(200, ok_list, &codec).unwrap().is_empty());

    assert!(
      GetOrderByClientOrderId::new(aid, ThinVec::empty())
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let obci = GetOrderByClientOrderId::new(
      aid,
      ThinVec::from([
        ClientOrderId::from_static("c1"),
        ClientOrderId::from_static("c2"),
      ]),
    );
    assert!(
      obci
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("clientOrderIdList=c1%2Cc2")
    );
    assert!(obci.decode(200, ok_list, &codec).unwrap().is_empty());

    // --- transfer.rs ---
    let make_xfer = |amount: Decimal, recv: AccountId, sig: &'static str| {
      PostCreateTransferOut::new(TransferRequest::new(
        aid,
        usdc,
        amount,
        recv,
        ClientTransferId::from_static("tx-1"),
        TransferReason::UserTransfer,
        Nonce::new(1),
        TimestampMs::new(100),
        HexData::from_static(sig),
      ))
    };
    assert!(
      make_xfer(Decimal::ZERO, aid2, "0xab")
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    assert!(
      make_xfer(Decimal::ONE, aid, "0xab")
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    assert!(
      make_xfer(Decimal::ONE, aid2, "0xzz")
        .encode(&codec)
        .unwrap_err()
        .is_invalid_hex_data()
    );
    assert_eq!(
      make_xfer(Decimal::ONE, aid2, "0xab")
        .decode(
          200,
          br#"{"code":"SUCCESS","data":{"transferOutId":"5"}}"#,
          &codec
        )
        .unwrap()
        .transfer_out_id(),
      TransferId::new(5)
    );

    let ok_avail = br#"{"code":"SUCCESS","data":{"availableAmount":"50"}}"#;
    assert_eq!(
      GetTransferOutAvailableAmount::new(aid, usdc)
        .decode(200, ok_avail, &codec)
        .unwrap()
        .available_amount(),
      Decimal::from(50_u32)
    );

    assert!(
      GetBatchTransferOutAvailableAmount::new(ThinVec::empty(), usdc)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let batch_op = GetBatchTransferOutAvailableAmount::new(ThinVec::from([aid, aid2]), usdc);
    assert!(
      batch_op
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("%2C")
    );
    assert_eq!(
      batch_op
        .decode(
          200,
          br#"{"code":"SUCCESS","data":{"accountID2trnasferOutAvaliableAmountMap":{},"totalCount":0,"successCount":0,"failedCount":0}}"#,
          &codec,
        )
        .unwrap()
        .total_count(),
      0
    );

    assert!(
      GetTransferInById::new(aid, ThinVec::empty())
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    assert!(
      GetTransferInById::new(aid, ThinVec::from([TransferId::new(1), TransferId::new(2)]))
        .decode(200, ok_list, &codec)
        .unwrap()
        .is_empty()
    );

    assert!(
      GetTransferInPage::new(aid, 0)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let tip = GetTransferInPage::new(aid, 10).with_offset_data(PageOffset::from_static("ti1"));
    assert!(
      tip
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("offsetData=ti1")
    );
    assert!(
      tip
        .decode(200, ok_page, &codec)
        .unwrap()
        .data_list()
        .is_empty()
    );

    assert!(
      GetTransferOutById::new(aid, ThinVec::empty())
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    assert!(
      GetTransferOutById::new(aid, ThinVec::from([TransferId::new(1), TransferId::new(2)]))
        .decode(200, ok_list, &codec)
        .unwrap()
        .is_empty()
    );

    assert!(
      GetTransferOutPage::new(aid, 0)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let top = GetTransferOutPage::new(aid, 10).with_offset_data(PageOffset::from_static("to1"));
    assert!(
      top
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("offsetData=to1")
    );
    assert!(
      top
        .decode(200, ok_page, &codec)
        .unwrap()
        .data_list()
        .is_empty()
    );

    assert_eq!(
      GetAvailableWithdrawAmount::new(aid, usdc)
        .decode(200, ok_avail, &codec)
        .unwrap()
        .available_amount(),
      Decimal::from(50_u32)
    );

    let make_wd = |amount: Decimal, addr: &'static str, sig: &'static str| {
      WithdrawRequest::new(
        aid,
        usdc,
        amount,
        EvmAddress::from_static(addr),
        ClientTransferId::from_static("wd-1"),
        Nonce::new(1),
        TimestampMs::new(100),
        HexData::from_static(sig),
      )
    };
    assert!(
      PostCreateNormalWithdraw::new(make_wd(Decimal::ZERO, EvmAddress::ZERO_STR, "0xab"))
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    assert!(
      PostCreateFastWithdraw::new(make_wd(Decimal::ONE, "0xbad", "0xab"))
        .encode(&codec)
        .unwrap_err()
        .is_invalid_evm_address()
    );
    assert!(
      PostCreateCrossWithdraw::new(make_wd(Decimal::ONE, EvmAddress::ZERO_STR, "0xzz"))
        .encode(&codec)
        .unwrap_err()
        .is_invalid_hex_data()
    );
    let ok_wd = br#"{"code":"SUCCESS","data":{"id":"1","coinId":"1000","amount":"10"}}"#;
    let valid_wd = make_wd(Decimal::ONE, EvmAddress::ZERO_STR, "0xab");
    assert_eq!(
      PostCreateNormalWithdraw::new(valid_wd.clone())
        .decode(200, ok_wd, &codec)
        .unwrap()
        .id(),
      TransferId::new(1)
    );
    assert_eq!(
      PostCreateFastWithdraw::new(valid_wd.clone())
        .decode(200, ok_wd, &codec)
        .unwrap()
        .id(),
      TransferId::new(1)
    );
    assert_eq!(
      PostCreateCrossWithdraw::new(valid_wd)
        .decode(200, ok_wd, &codec)
        .unwrap()
        .id(),
      TransferId::new(1)
    );

    // --- asset.rs ---
    let make_attempt = |amount: Decimal| {
      UnifiedAssetAttempt::new(
        EvmAddress::from_static(EvmAddress::ZERO_STR),
        "perpv2",
        "1",
        EvmAddress::from_static(EvmAddress::NATIVE_TOKEN_STR),
        amount,
        Decimal::ZERO,
        "chain-42161",
        EvmAddress::ZERO_STR,
      )
    };
    assert!(
      PostGetFeeByAssetFlow::new(AssetFlowAttemptRequest::new(make_attempt(Decimal::ZERO)))
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    assert!(
      PostGetEip712Data::new(AssetFlowAttemptRequest::new(make_attempt(Decimal::ZERO)))
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    assert!(
      PostGetDepositData::new(GetDepositDataRequest::new(make_attempt(Decimal::ZERO)))
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    assert!(
      PostSubmitAssetFlow::new(SubmitAssetFlowRequest::new(
        make_attempt(Decimal::ZERO),
        HexData::from_static("0xab"),
      ))
      .encode(&codec)
      .unwrap_err()
      .is_invalid_parameter()
    );
    assert!(
      PostSubmitAssetFlow::new(SubmitAssetFlowRequest::new(
        make_attempt(Decimal::ONE),
        HexData::from_static("0xzz"),
      ))
      .encode(&codec)
      .unwrap_err()
      .is_invalid_hex_data()
    );

    let ok_attempt = make_attempt(Decimal::ONE);
    assert_eq!(
      PostGetFeeByAssetFlow::new(AssetFlowAttemptRequest::new(ok_attempt.clone()))
        .decode(200, br#"{"code":"SUCCESS","data":{"fee":"1.5"}}"#, &codec)
        .unwrap()
        .fee(),
      Decimal::from_str_exact("1.5").unwrap()
    );
    assert_eq!(
      PostGetEip712Data::new(AssetFlowAttemptRequest::new(ok_attempt.clone()))
        .decode(
          200,
          br#"{"code":"SUCCESS","data":{"types":{},"primaryType":"AssetFlowAttempt","domain":{}}}"#,
          &codec,
        )
        .unwrap()
        .primary_type(),
      "AssetFlowAttempt"
    );
    assert_eq!(
      PostGetDepositData::new(GetDepositDataRequest::new(ok_attempt.clone()))
        .decode(
          200,
          br#"{"code":"SUCCESS","data":{"chainId":42161,"to":"0x0000000000000000000000000000000000000000","data":"0xab","value":"0"}}"#,
          &codec,
        )
        .unwrap()
        .chain_id()
        .get(),
      42161
    );
    assert_eq!(
      PostSubmitAssetFlow::new(SubmitAssetFlowRequest::new(
        ok_attempt,
        HexData::from_static("0xab"),
      ))
      .decode(
        200,
        br#"{"code":"SUCCESS","data":{"flowId":"f-1"}}"#,
        &codec
      )
      .unwrap()
      .flow_id(),
      "f-1"
    );
  }

  #[test]
  fn ws_book_and_sessions_remaining_branches_coverage() {
    struct BadUtf8Codec;

    impl JsonCodec for BadUtf8Codec {
      fn encode_vec<T: serde::Serialize + ?Sized>(
        &self,
        _value: &T,
      ) -> Result<std::vec::Vec<u8>, tidecurl_utils::JsonError> {
        Ok(std::vec![0xff, 0xfe])
      }

      fn decode_slice<T: serde::de::DeserializeOwned>(
        &self,
        bytes: &[u8],
      ) -> Result<T, tidecurl_utils::JsonError> {
        SerdeJson.decode_slice(bytes)
      }
    }

    let codec = SerdeJson;
    let cid = ContractId::new(30_000_001);

    // L2BookState: stale snapshot, unversioned snapshot + unversioned delta, DepthType::Unknown.
    let mut book = L2BookState::new(cid);
    let snap_100: OrderBook = codec
      .decode_slice(br#"{"asks":[],"bids":[],"contractId":"30000001","depthType":"SNAPSHOT","endVersion":"100","level":15,"startVersion":"99"}"#)
      .unwrap();
    assert_eq!(
      book.apply_order_book(&snap_100),
      BookApplyOutcome::AppliedSnapshot
    );
    let snap_50: OrderBook = codec
      .decode_slice(br#"{"asks":[],"bids":[],"contractId":"30000001","depthType":"SNAPSHOT","endVersion":"50","level":15,"startVersion":"49"}"#)
      .unwrap();
    assert_eq!(
      book.apply_order_book(&snap_50),
      BookApplyOutcome::IgnoredStale
    );

    let mut unversioned = L2BookState::new(cid);
    let snap_nov: OrderBook = codec
      .decode_slice(br#"{"asks":[{"price":"100","size":"1"}],"bids":[],"contractId":"30000001","depthType":"SNAPSHOT","level":15}"#)
      .unwrap();
    assert_eq!(
      unversioned.apply_order_book(&snap_nov),
      BookApplyOutcome::AppliedSnapshot
    );
    let delta_nov: OrderBook = codec
      .decode_slice(br#"{"asks":[{"price":"101","size":"2"}],"bids":[],"contractId":"30000001","depthType":"CHANGED","level":15}"#)
      .unwrap();
    assert_eq!(
      unversioned.apply_order_book(&delta_nov),
      BookApplyOutcome::AppliedDelta
    );
    let unk: OrderBook = codec
      .decode_slice(br#"{"asks":[],"bids":[],"contractId":"30000001","depthType":"UNKNOWN_DEPTH_TYPE","level":15}"#)
      .unwrap();
    assert_eq!(
      unversioned.apply_order_book(&unk),
      BookApplyOutcome::NeedsResync
    );

    // WsPublicSession: default config, desired_channels, disconnected on_tick/on_disconnected/unsubscribe,
    // missing unsubscribe, whitespace frame, on_ping/on_pong, BadUtf8Codec InvalidUtf8 error.
    let cfg = WsSessionConfig::default();
    let mut pub_ws = WsPublicSession::new(cfg);
    assert_eq!(pub_ws.config(), cfg);
    pub_ws.on_tick(1_000);
    pub_ws.on_disconnected();
    assert!(pub_ws.subscribe_raw("metadata", &codec).unwrap());
    assert_eq!(pub_ws.desired_channels().len(), 1);
    assert!(!pub_ws.unsubscribe_raw("not-subscribed", &codec).unwrap());
    assert!(pub_ws.unsubscribe_raw("metadata", &codec).unwrap());
    assert!(pub_ws.poll_outbound().is_none());

    pub_ws.on_connected(1_000, &codec).unwrap();
    pub_ws.on_text_frame(1_100, "  \t\r\n ", &codec).unwrap();
    pub_ws.on_ping(1_200, b"hi");
    assert_eq!(
      pub_ws.poll_outbound(),
      Some(WsOutbound::SendPong(std::vec![b'h', b'i']))
    );
    pub_ws.on_pong(1_300);
    assert!(
      pub_ws
        .subscribe_raw("metadata", &BadUtf8Codec)
        .unwrap_err()
        .is_decode()
    );

    // WsPrivateSession: disconnected on_tick/on_disconnected, whitespace frame, pong,
    // incremental event before snapshot, on_ping/on_pong/on_tick, BadUtf8Codec InvalidUtf8 error.
    let mut priv_ws = WsPrivateSession::new(cfg);
    assert_eq!(priv_ws.config(), cfg);
    priv_ws.on_tick(1_000);
    priv_ws.on_disconnected();
    priv_ws.on_connected(1_000);
    priv_ws.on_text_frame(1_100, "   ", &codec).unwrap();
    priv_ws
      .on_text_frame(1_200, r#"{"type":"pong","time":"1200"}"#, &codec)
      .unwrap();
    let _ = priv_ws.poll_event(); // TransportConnected
    assert!(priv_ws.poll_event().unwrap().is_pong());
    priv_ws
      .on_text_frame(
        1_300,
        r#"{"type":"trade-event","content":{"event":"ORDER_UPDATE","version":5,"time":1300,"accountId":0,"data":{}}}"#,
        &codec,
      )
      .unwrap();
    assert_eq!(priv_ws.last_version(), Some(5));
    priv_ws.on_ping(1_400, b"ok");
    assert_eq!(
      priv_ws.poll_outbound(),
      Some(WsOutbound::SendPong(std::vec![b'o', b'k']))
    );
    priv_ws.on_pong(1_500);
    priv_ws.on_tick(21_500);
    assert!(priv_ws.poll_outbound().unwrap().is_send_text());
    priv_ws.on_tick(31_500);
    assert_eq!(priv_ws.poll_outbound(), Some(WsOutbound::Reconnect));
    assert!(
      priv_ws
        .on_text_frame(31_600, r#"{"type":"ping","time":"31600"}"#, &BadUtf8Codec,)
        .unwrap_err()
        .is_decode()
    );
  }
}
