//! Offline regression fixtures captured from live edgeX V2 mainnet REST and WebSocket endpoints
//! and sanitized of third-party RPC keys.
//!
//! Exercises full `HttpOperation::decode` and `WsPublicSession::on_text_frame` + `L2BookState`
//! decoding under both `serde` and `strict-serde` without requiring network access.

#![cfg(all(feature = "std", feature = "serde"))]

use edgecurl::{
  proto::{
    BookApplyOutcome, DecodeError, DefaultJsonCodec, HttpOperation, L2BookState, WsPublicEvent,
    WsPublicSession, WsSessionConfig,
    http::{
      account::GetAccountAsset,
      public::{GetDepth, GetMarketStatus, GetMetaData, GetTicker},
    },
  },
  types::{
    AccountId, ContractId, Decimal, DepthLevel, DepthType, LiquidityLevel, ResponseCode, Utf8Bytes,
    WsDataType, ws::QuoteEventPayload,
  },
};

#[test]
fn rest_metadata_with_contract_display_aliases_decodes() {
  let raw = br#"{
    "code":"SUCCESS",
    "data":{
      "global":{
        "appEnv":"mainnet",
        "appName":"edgeX",
        "appOnlySignOn":"https://pro.edgex.exchange",
        "boosterRatio":"1",
        "chainId":"0xd0f",
        "chasePriceBoundRatio":"0.05",
        "collateralCoinId":"1000",
        "contractAddress":"0xeeb3fb05cca17745cbdf193a9b16537efb68fac8",
        "demoSelfClaimAmount":"10000",
        "demoSelfClaimEquityThreshold":"1000",
        "fastWithdrawAccountId":"0",
        "fastWithdrawAccountL2Key":"0x0",
        "fastWithdrawMaxAmount":"0",
        "fastWithdrawRegistryAddress":"0x0000000000000000000000000000000000000000",
        "feeAccountId":"751487024678044377",
        "fundingValidityPeriod":86400,
        "isolatedMarginSignPermission":"0x10",
        "isolatedMarginSigner":"0x64895bC7F897b523399D2b73db0e382020a62Ecb",
        "maintenanceReason":"",
        "maxFundingRate":12000,
        "minTransferSize":"1",
        "nativeChainId":"3343",
        "perpVaultAddress":"0x48fc02c5bD34Af7086a5C70D4C59d18d10A557b5",
        "poolAccountId":"0",
        "poolAccountL2Key":"0x0",
        "priceValidityPeriod":86400,
        "spotVaultAddress":"0x87E11A60e6FdDE29d86ce446aE06dDBc19D78E53",
        "transferCoinId":"1000",
        "transferLimitEnable":false,
        "transferTokenAddress":"0x98d2919b9A214E6Fa5384AC81E6864bA686Ad74c",
        "transferTokenDecimals":6,
        "twapMaxRuntime":"86400",
        "twapMinRuntime":"300"
      },
      "coinList":[
        {"assetId":"0x2ce625e94458d39dd0bf3b45a843544dd4a14b8169045a3a3d15aa564b936c5","coinId":"1000","coinName":"USDC","iconUrl":"https://static.edgex.exchange/icons/coin/USDC.png","resolution":"0xf4240","showStepSize":"0.0001","stepSize":"0.000001"}
      ],
      "contractList":[
        {
          "baseCoinId":"1001","contractId":"30000001","contractName":"BTCUSDC",
          "defaultLeverage":"10","defaultMakerFeeRate":"0.0004","defaultTakerFeeRate":"0.00045",
          "displayDigitMerge":"0.1,1,5,10","displayHotIcon":true,"displayMaxLeverage":"100",
          "displayMinLeverage":"1","displayNewIcon":false,"enableBoosterCredit":true,
          "enableDisplay":true,"enableOpenPosition":true,"enableTrade":true,
          "fundingImpactMarginNotional":"10","fundingInterestRate":"0.0003",
          "fundingMaxRate":"0.002","fundingMinRate":"-0.002",
          "fundingQuoteImpactMarginNotional":"10","fundingRateIntervalMin":"240",
          "isFx":false,"isStock":false,"liquidateFeeRate":"0.01",
          "matchServerName":"edgex-match-server","maxMarketPositionSize":"500",
          "maxOrderBuyPriceRatio":"0.05","maxOrderSize":"100","maxPositionSize":"300",
          "minOrderSellPriceRatio":"0.05","minOrderSize":"0.001","openSizeReduceRatio":"0.99",
          "oraclePriceQuorum":"1","oraclePriceSignedAssetIds":["BTCUSD"],
          "oraclePriceSigners":["0xb50cbeba205ddb685db2497eaea07f31a18a53ad"],
          "quoteCoinId":"1000","resolution":"10000000000",
          "riskTierList":[
            {"maintenanceMarginRate":"0.005","maxLeverage":"100","positionValueUpperBound":"1000000","risk":"21474836","tier":1,"upperBound":"4294967296000000000000"}
          ],
          "stepSize":"0.001","syntheticAssetId":"0x425443322d31300000000000000000",
          "tickSize":"0.1","tpslSpreadProtectionThreshold":"0.05"
        }
      ],
      "contractDisplayAliases":{
        "40000001":"30000001",
        "40000002":"30000002",
        "40000039":"30000039",
        "40000079":"30000079"
      }
    },
    "errorParam":null,"msg":null,"requestTime":"1798210051000","responseTime":"1798210051002","traceId":""
  }"#;

  let codec = DefaultJsonCodec::default();
  let meta = GetMetaData::new().decode(200, raw, &codec).unwrap();
  assert_eq!(meta.contract_list().len(), 1);
  let aliases = meta.contract_display_aliases().unwrap();
  assert_eq!(aliases.len(), 4);
  assert_eq!(
    aliases.get(&ContractId::new(40_000_001)),
    Some(&ContractId::new(30_000_001))
  );
  assert_eq!(
    aliases.get(&ContractId::new(40_000_079)),
    Some(&ContractId::new(30_000_079))
  );
}

#[test]
fn rest_fx_ticker_stock_market_status_and_gateway_header_error_decode() {
  let codec = DefaultJsonCodec::default();

  // Live REST getTicker for an FX contract (`30000161` JPYUSDC) with zero 24h volume.
  let fx_ticker_raw = br#"{"code":"SUCCESS","data":[{"close":"0.006445","contractId":"30000161","contractName":"JPYUSDC","endTime":"1798209900000","fundingRate":"0.00032464","fundingTime":"1798200000000","high":"0.006445","highTime":"1789563141860","indexPrice":"0.006186971182029621","lastPrice":"0.006445","low":"0.006445","lowTime":"1789563141860","markPrice":"0.006185871507816513","nextFundingTime":"1798214400000","open":"0.006445","openInterest":"0","oraclePrice":"0.006185871507816513","priceChange":"-0.000042","priceChangePercent":"-0.006474","size":"0","startTime":"1798121700000","trades":"0","value":"0"}],"errorParam":null,"msg":null,"requestTime":"1798210219033","responseTime":"1798210219033","traceId":""}"#;
  let tickers = GetTicker::new(ContractId::new(30_000_161))
    .decode(200, fx_ticker_raw, &codec)
    .unwrap();
  assert_eq!(tickers.len(), 1);
  assert_eq!(tickers[0].contract_name(), "JPYUSDC");
  assert!(tickers[0].liquidity().is_none());

  // Live REST getMarketStatus for a closed stock perpetual (`30000010` SPYUSDC).
  let stock_status_raw = br#"{"code":"SUCCESS","data":{"contractId":30000010,"force":false,"limitHighPrice":"0","limitLowPrice":"0","markPrice":"740.3194341651","status":false},"errorParam":null,"msg":null,"requestTime":"1798210059681","responseTime":"1798210059683","traceId":""}"#;
  let stock_status = GetMarketStatus::new()
    .with_contract_id(ContractId::new(30_000_010))
    .decode(200, stock_status_raw, &codec)
    .unwrap();
  assert_eq!(stock_status.contract_id(), ContractId::new(30_000_010));
  assert!(!stock_status.status());
  assert_eq!(
    stock_status.mark_price(),
    Decimal::from_str_exact("740.3194341651").unwrap()
  );

  // Live REST getDepth returning an empty array for a quiet FX book.
  let empty_depth_raw = br#"{"code":"SUCCESS","data":[],"errorParam":null,"msg":null,"requestTime":"1798210259204","responseTime":"1798210259204","traceId":""}"#;
  let empty_books = GetDepth::new(ContractId::new(30_000_162), DepthLevel::L15)
    .decode(200, empty_depth_raw, &codec)
    .unwrap();
  assert!(empty_books.is_empty());

  // Live HTTP 400 GATEWAY_HEADER_REQUIRED rejection for an unauthenticated private endpoint.
  let missing_header_raw = br#"{"code":"GATEWAY_HEADER_REQUIRED","data":null,"errorParam":null,"msg":"header required : 'X-edgeX-Api-Key'","requestTime":"1798210064824","responseTime":"1798210064824","traceId":""}"#;
  let err = GetAccountAsset::new(AccountId::new(1))
    .decode(400, missing_header_raw, &codec)
    .unwrap_err();
  let DecodeError::Api(api) = err else {
    panic!("expected DecodeError::Api for GATEWAY_HEADER_REQUIRED, got {err:?}");
  };
  assert_eq!(api.status(), 400);
  assert_eq!(api.code(), &ResponseCode::GatewayHeaderRequired);
  assert_eq!(api.msg(), Some("header required : 'X-edgeX-Api-Key'"));
}

#[test]
fn ws_public_session_decodes_metadata_aliases_fx_liquidity_and_depth_deltas() {
  let codec = DefaultJsonCodec::default();
  let mut session = WsPublicSession::new(WsSessionConfig::default());
  session.on_connected(0, &codec).unwrap();
  assert_eq!(
    session.poll_event(),
    Some(WsPublicEvent::TransportConnected)
  );

  // 1. Live WS `metadata` snapshot emitting singular `oraclePriceSignedAssetId` &
  //    `oraclePriceSigner` and inline `global.collateralCoin`.
  let ws_meta_frame = r#"{"type":"quote-event","channel":"metadata","content":{"channel":"metadata","data":[{"coinList":[{"assetId":"0x2ce625e94458d39dd0bf3b45a843544dd4a14b8169045a3a3d15aa564b936c5","coinId":"1000","coinName":"USDC","iconUrl":"https://static.edgex.exchange/icons/coin/USDC.png","resolution":"0xf4240","showStepSize":"0.0001","stepSize":"0.000001"}],"contractList":[{"baseCoinId":"1001","contractId":"30000001","contractName":"BTCUSDC","defaultLeverage":"10","defaultMakerFeeRate":"0.0004","defaultTakerFeeRate":"0.00045","displayDigitMerge":"0.1,1,5,10","displayHotIcon":true,"displayMaxLeverage":"100","displayMinLeverage":"1","displayNewIcon":false,"enableBoosterCredit":true,"enableDisplay":true,"enableOpenPosition":true,"enableTrade":true,"fundingImpactMarginNotional":"10","fundingInterestRate":"0.0003","fundingMaxRate":"0.002","fundingMinRate":"-0.002","fundingRateIntervalMin":"240","liquidateFeeRate":"0.01","matchServerName":"edgex-match-server","maxOrderBuyPriceRatio":"0.05","maxOrderSize":"100","maxPositionSize":"300","minOrderSellPriceRatio":"0.05","minOrderSize":"0.001","oraclePriceQuorum":"0x1","oraclePriceSignedAssetId":["BTCUSD"],"oraclePriceSigner":["0xb91C675E0c0Ecfd4c16f97B110376C3C224061d8"],"quoteCoinId":"1000","resolution":"0x2540be400","riskTierList":[{"maintenanceMarginRate":"0.005","maxLeverage":"100","positionValueUpperBound":"1000000","risk":"21474836","tier":1,"upperBound":"4294967296000000000000"}],"stepSize":"0.001","syntheticAssetId":"0x425443322d31300000000000000000","tickSize":"0.1","tpslSpreadProtectionThreshold":"0.05"}],"global":{"appEnv":"mainnet","appName":"edgeX","appOnlySignOn":"https://pro.edgex.exchange","boosterRatio":"1","chainId":"0xd0f","collateralCoin":{"assetId":"0x2ce625e94458d39dd0bf3b45a843544dd4a14b8169045a3a3d15aa564b936c5","coinId":"1000","coinName":"USDC","iconUrl":"https://static.edgex.exchange/icons/coin/USDC.png","resolution":"0xf4240","showStepSize":"0.0001","stepSize":"0.000001"},"contractAddress":"0xeeb3fb05cca17745cbdf193a9b16537efb68fac8","fastWithdrawAccountId":"0","fastWithdrawAccountL2Key":"0x0","fastWithdrawMaxAmount":"0","fastWithdrawRegistryAddress":"0x0000000000000000000000000000000000000000","feeAccountId":"751487024678044377","fundingValidityPeriod":86400,"isolatedMarginSignPermission":"","isolatedMarginSigner":"","maxFundingRate":12000,"ordersTreeHeight":0,"poolAccountId":"0","poolAccountL2Key":"0x0","positionsTreeHeight":0,"priceValidityPeriod":86400},"multiChain":{"chainList":[{"blockTime":"12","chain":"Edge","chainIconUrl":"https://static.edgex.exchange/icons/coin/EDGEX.png","chainId":"3343","contractAddress":"","depositGasFeeLess":false,"feeLess":false,"feeRate":"","gasLess":false,"gasToken":"ETH","minFee":"","rpcUrl":"https://edge-rpc.example.invalid","tokenList":[{"decimals":"6","fixedRate":"","iconUrl":"https://static.edgex.exchange/icons/coin/USDC.png","pullOff":false,"token":"USDC","tokenAddress":"0x98d2919b9A214E6Fa5384AC81E6864bA686Ad74c","withdrawEnable":true}],"txConfirm":"10","webTxUrl":"https://edge-explorer.example.invalid/tx/","withdrawGasFeeLess":false}]}}],"dataType":"Snapshot"}}"#;
  session.on_text_frame(100, ws_meta_frame, &codec).unwrap();
  let Some(WsPublicEvent::QuoteEvent(meta_ev)) = session.poll_event() else {
    panic!("expected QuoteEvent for metadata");
  };
  assert_eq!(meta_ev.data_type(), WsDataType::Snapshot);
  let QuoteEventPayload::Metadata(meta_items) = meta_ev.into_payload() else {
    panic!("expected Metadata payload");
  };
  assert_eq!(
    meta_items[0].contract_list()[0]
      .oracle_price_signed_asset_ids()
      .as_slice(),
    &[Utf8Bytes::from_static("BTCUSD")]
  );
  assert_eq!(
    meta_items[0].contract_list()[0]
      .oracle_price_signers()
      .as_slice(),
    &[Utf8Bytes::from_static(
      "0xb91C675E0c0Ecfd4c16f97B110376C3C224061d8"
    )]
  );

  // 2. Live WS `ticker.all.1s` push containing an FX contract with `liquidity: "MEDIUM"`.
  let ws_ticker_frame = r#"{"type":"quote-event","channel":"ticker.all.1s","content":{"channel":"ticker.all.1s","data":[{"bestAskPrice":"0","bestBidPrice":"0","close":"0.006445","contractId":"30000161","contractName":"JPYUSDC","endTime":"1798209900000","fundingRate":"0.00029879","fundingTime":"1798200000000","high":"0.006445","highTime":"1789563141860","indexPrice":"0.006186972840634292","lastPrice":"0.006445","liquidity":"MEDIUM","low":"0.006445","lowTime":"1789563141860","markPrice":"0.006186727104163828","marketOpen":true,"nextFundingTime":"1798214400000","open":"0.006445","openInterest":"0","oraclePrice":"0.006186727104163828","priceChange":"-0.000042","priceChangePercent":"-0.006474","size":"0","startTime":"1798121700000","trades":"0","value":"0"}],"dataType":"changed"}}"#;
  session.on_text_frame(200, ws_ticker_frame, &codec).unwrap();
  let Some(WsPublicEvent::QuoteEvent(tk_ev)) = session.poll_event() else {
    panic!("expected QuoteEvent for ticker.all.1s");
  };
  assert_eq!(tk_ev.data_type(), WsDataType::Changed);
  let QuoteEventPayload::Ticker(tk_items) = tk_ev.into_payload() else {
    panic!("expected Ticker payload");
  };
  assert_eq!(tk_items[0].liquidity(), Some(&LiquidityLevel::Medium));

  // 3. Live WS `depth.30000001.15` snapshot followed by a version-chained `CHANGED` delta
  //    (`startVersion == prev.endVersion`).
  let ws_depth_snap = r#"{"type":"quote-event","channel":"depth.30000001.15","content":{"channel":"depth.30000001.15","data":[{"asks":[{"price":"49418.5","size":"1.881"},{"price":"49418.6","size":"2.024"}],"bids":[{"price":"49418.0","size":"1.500"},{"price":"49417.9","size":"2.100"}],"contractId":"30000001","contractName":"BTCUSDC","depthType":"SNAPSHOT","endVersion":"3849680430","level":15,"startVersion":"3849680348"}],"dataType":"Snapshot"}}"#;
  let ws_depth_delta = r#"{"type":"quote-event","channel":"depth.30000001.15","content":{"channel":"depth.30000001.15","data":[{"asks":[{"price":"49418.5","size":"0"}],"bids":[{"price":"49418.1","size":"0.750"}],"contractId":"30000001","contractName":"BTCUSDC","depthType":"CHANGED","endVersion":"3849680431","level":15,"startVersion":"3849680430"}],"dataType":"changed"}}"#;

  let mut book = L2BookState::new(ContractId::new(30_000_001));
  session.on_text_frame(300, ws_depth_snap, &codec).unwrap();
  let Some(WsPublicEvent::QuoteEvent(snap_ev)) = session.poll_event() else {
    panic!("expected depth Snapshot event");
  };
  let QuoteEventPayload::Depth(snap_books) = snap_ev.into_payload() else {
    panic!("expected Depth payload");
  };
  assert_eq!(snap_books[0].depth_type(), DepthType::Snapshot);
  assert_eq!(
    book.apply_order_book(&snap_books[0]),
    BookApplyOutcome::AppliedSnapshot
  );

  session.on_text_frame(400, ws_depth_delta, &codec).unwrap();
  let Some(WsPublicEvent::QuoteEvent(delta_ev)) = session.poll_event() else {
    panic!("expected depth Changed event");
  };
  let QuoteEventPayload::Depth(delta_books) = delta_ev.into_payload() else {
    panic!("expected Depth payload");
  };
  assert_eq!(delta_books[0].depth_type(), DepthType::Changed);
  assert_eq!(
    book.apply_order_book(&delta_books[0]),
    BookApplyOutcome::AppliedDelta
  );
  assert!(book.is_synced());
  assert_eq!(book.last_version(), Some(3_849_680_431));
  assert_eq!(
    book.best_bid(),
    Some((
      Decimal::from_str_exact("49418.1").unwrap(),
      Decimal::from_str_exact("0.750").unwrap(),
    ))
  );
  assert_eq!(
    book.best_ask(),
    Some((
      Decimal::from_str_exact("49418.6").unwrap(),
      Decimal::from_str_exact("2.024").unwrap(),
    ))
  );
}
