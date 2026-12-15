#![allow(
  clippy::mutable_key_type,
  reason = "packvec::Utf8Bytes has immutable Eq/Ord/Hash; its internal UnsafeCell is layout-only"
)]

use core::mem::size_of;

use crate::{
  AccountId, CoinId, ContractId, Decimal, DepthLevel, DepthType, Empty, FillDirection, HexU64,
  HexU128, InvalidEvmAddressError, InvalidHexDataError, InvalidMarginModeError, KlineId,
  KlineInterval, KlinePriceType, MarginMode, Nonce, OrderId, OrderSide, ParseDecimalError,
  ParseEnumError, ParseHexIntError, StringId, ThinVec, TimestampMs, TimestampMsStr, TimestampSec,
  TransactionId, TransferId, UserId, Utf8Bytes, VERSION, WsDataType,
  rest::{ASSET_MAINNET_BASE_URL, REST_MAINNET_BASE_URL},
};

#[test]
fn version_and_constants_are_non_empty() {
  assert!(!VERSION.is_empty());
  assert_eq!(
    REST_MAINNET_BASE_URL,
    "https://edgex-prod-v2.edgex.exchange"
  );
  assert_eq!(ASSET_MAINNET_BASE_URL, "https://spot.edgex.exchange");
}

#[test]
fn decimal_exact_precision_and_arithmetic() {
  let mark = Decimal::from_str_exact("45353.405843252045173415").unwrap();
  assert_eq!(mark.scale(), 18);
  assert!(mark.is_positive());
  assert!(!mark.is_negative());
  assert!(!mark.is_zero());

  let trailing = Decimal::from_str_exact("100.00").unwrap();
  assert_eq!(trailing.scale(), 2);
  assert_eq!(trailing.normalize().scale(), 0);

  let from_utf8 = Decimal::try_from(Utf8Bytes::from_static("-0.00015549")).unwrap();
  assert!(from_utf8.is_negative());
  assert_eq!(
    from_utf8.abs(),
    Decimal::from_str_exact("0.00015549").unwrap()
  );

  let scaled_i = Decimal::from_scaled_i64(-12345, 2).unwrap();
  assert_eq!(scaled_i, Decimal::from_str_exact("-123.45").unwrap());
  let scaled_u = Decimal::from_scaled_u64(500, 4).unwrap();
  assert_eq!(scaled_u, Decimal::from_str_exact("0.0500").unwrap());
  assert!(Decimal::from_scaled_u64(1, 29).is_none());

  let sum = Decimal::ONE.checked_add(Decimal::TEN).unwrap();
  assert_eq!(sum, Decimal::from(11_u32));
  assert_eq!(sum.checked_sub(Decimal::TEN).unwrap(), Decimal::ONE);
  assert_eq!(
    Decimal::TEN.checked_mul(Decimal::TEN).unwrap(),
    Decimal::from(100_i32)
  );
  assert!(Decimal::ONE.checked_div(Decimal::ZERO).is_none());

  let err: ParseDecimalError = Decimal::from_str_exact("not-a-number").unwrap_err();
  assert!(!std::format!("{err}").is_empty());
}

#[test]
fn hex_u64_and_hex_u128_roundtrips() {
  let chain: HexU64 = "0xd0f".parse().unwrap();
  assert_eq!(chain.get(), 3343);
  assert_eq!(std::format!("{chain}"), "0xd0f");
  assert_eq!(
    HexU64::from_hex_or_dec_str("0xF4240").unwrap().get(),
    1_000_000
  );
  assert_eq!(
    HexU64::from_hex_or_dec_str("10000000000").unwrap().get(),
    10_000_000_000
  );
  assert_eq!(
    HexU64::from_hex_or_dec_str("0x"),
    Err(ParseHexIntError::new())
  );
  assert_eq!(
    HexU64::from_hex_or_dec_str(""),
    Err(ParseHexIntError::new())
  );

  let upper: HexU128 = "340282366920938463463374607431768211455".parse().unwrap();
  assert_eq!(upper.get(), u128::MAX);
  assert_eq!(
    HexU128::from_hex_or_dec_str("0xffffffffffffffffffffffffffffffff").unwrap(),
    upper
  );
  assert_eq!(
    HexU128::from_hex_or_dec_str("nope"),
    Err(ParseHexIntError::new())
  );
}

#[test]
fn core_ids_timestamps_and_thin_vec_niche() {
  assert_eq!(size_of::<ThinVec<u64>>(), size_of::<usize>());
  assert_eq!(size_of::<Option<ThinVec<u64>>>(), size_of::<usize>());
  fn default_of<T: Default>() -> T {
    T::default()
  }
  assert_eq!(default_of::<Empty>(), Empty);

  let cid: ContractId = "30000001".parse().unwrap();
  assert_eq!(cid.get(), 30_000_001);
  assert!(!cid.is_zero());
  assert_eq!(CoinId::new(1000).get(), 1000);
  assert_eq!(AccountId::from(42_u64).get(), 42);
  assert_eq!(UserId::from(7_u64).get(), 7);
  assert_eq!(OrderId::from(99_u64).get(), 99);
  assert_eq!(KlineId::from(100_u64).get(), 100);
  assert_eq!(TransactionId::from(101_u64).get(), 101);
  assert_eq!(TransferId::from(102_u64).get(), 102);
  assert_eq!(Nonce::from(103_u64).get(), 103);
  assert_eq!(StringId::from(104_u64).get(), 104);

  let ts_ms: TimestampMsStr = TimestampMs::new(1_797_304_285_430);
  assert_eq!(ts_ms.as_secs_trunc(), TimestampSec::new(1_797_304_285));
  assert_eq!(
    TimestampSec::new(1_797_304_285).to_millis(),
    Some(TimestampMs::new(1_797_304_285_000))
  );
  assert!(TimestampSec::new(i64::MAX).to_millis().is_none());
  assert!(TimestampMs::ZERO.is_zero());
  assert!(TimestampSec::ZERO.is_zero());
}

#[test]
fn closed_enums_core_and_utf8_bytes_conversions() {
  assert_eq!(OrderSide::Buy.opposite(), OrderSide::Sell);
  assert!(OrderSide::Buy.is_buying_synthetic());
  assert!(!OrderSide::Sell.is_buying_synthetic());
  assert_eq!(
    OrderSide::try_from(Utf8Bytes::from_static("BUY")).unwrap(),
    OrderSide::Buy
  );
  assert_eq!(
    OrderSide::try_from("BOGUS"),
    Err(ParseEnumError::new("OrderSide"))
  );

  assert_eq!(MarginMode::Cross.as_u8(), 0);
  assert_eq!(MarginMode::Isolated.as_u8(), 1);
  assert_eq!(MarginMode::try_from(0_u8), Ok(MarginMode::Cross));
  assert_eq!(MarginMode::try_from(1_u8), Ok(MarginMode::Isolated));
  assert_eq!(
    MarginMode::try_from(2_u8),
    Err(InvalidMarginModeError::new(2))
  );
  assert_eq!("CROSS".parse::<MarginMode>().unwrap(), MarginMode::Cross);
  assert_eq!("1".parse::<MarginMode>().unwrap(), MarginMode::Isolated);
  assert_eq!(
    "ISOLATED".parse::<MarginMode>().unwrap(),
    MarginMode::Isolated
  );

  assert_eq!(
    "LAST_PRICE".parse::<KlinePriceType>().unwrap(),
    KlinePriceType::LastPrice
  );
  assert_eq!(
    "UNKNOWN_PRICE_TYPE".parse::<KlinePriceType>().unwrap(),
    KlinePriceType::Unknown
  );
  assert_eq!(KlineInterval::Minute1.as_duration().as_secs(), 60);
  assert_eq!(KlineInterval::Hour4.as_duration().as_secs(), 4 * 3600);
  assert_eq!(KlineInterval::Month1.as_duration().as_secs(), 30 * 86_400);

  assert_eq!(DepthLevel::L15.as_u32(), 15);
  assert_eq!(DepthLevel::L200.as_u32(), 200);
  assert_eq!(
    "SNAPSHOT".parse::<DepthType>().unwrap(),
    DepthType::Snapshot
  );
  assert_eq!(
    "MAKER".parse::<FillDirection>().unwrap(),
    FillDirection::Maker
  );
  assert_eq!(
    "Snapshot".parse::<WsDataType>().unwrap(),
    WsDataType::Snapshot
  );
  assert_eq!(
    "changed".parse::<WsDataType>().unwrap(),
    WsDataType::Changed
  );
  assert_eq!(
    "Changed".parse::<WsDataType>().unwrap(),
    WsDataType::Changed
  );

  assert_eq!(InvalidEvmAddressError::new(), InvalidEvmAddressError);
  assert_eq!(InvalidHexDataError::new(), InvalidHexDataError);
}

#[cfg(feature = "serde")]
mod core_serde_tests {
  use crate::{
    ContractId, Decimal, DepthLevel, Empty, HexU64, HexU128, MarginMode, TimestampMs, TimestampSec,
    WsDataType,
  };

  #[test]
  fn decimal_serde_is_strict_string_only() {
    let val: Decimal = serde_json::from_str(r#""45326.661462682909530416""#).unwrap();
    assert_eq!(
      serde_json::to_string(&val).unwrap(),
      r#""45326.661462682909530416""#
    );
    assert!(serde_json::from_str::<Decimal>("45326.66").is_err());
  }

  #[test]
  fn hex_ints_ids_and_timestamps_serde() {
    let h64: HexU64 = serde_json::from_str(r#""0xd0f""#).unwrap();
    assert_eq!(h64.get(), 3343);
    assert_eq!(serde_json::to_string(&h64).unwrap(), r#""0xd0f""#);
    assert_eq!(serde_json::from_str::<HexU64>(r#""3343""#).unwrap(), h64);
    assert_eq!(serde_json::from_str::<HexU64>("3343").unwrap(), h64);

    let h128: HexU128 =
      serde_json::from_str(r#""340282366920938463463374607431768211455""#).unwrap();
    assert_eq!(h128.get(), u128::MAX);
    assert_eq!(
      serde_json::to_string(&h128).unwrap(),
      r#""0xffffffffffffffffffffffffffffffff""#
    );

    let cid: ContractId = serde_json::from_str(r#""30000001""#).unwrap();
    assert_eq!(serde_json::to_string(&cid).unwrap(), r#""30000001""#);
    assert_eq!(serde_json::from_str::<ContractId>("30000001").unwrap(), cid);

    let ms: TimestampMs = serde_json::from_str(r#""1797304285430""#).unwrap();
    assert_eq!(serde_json::to_string(&ms).unwrap(), r#""1797304285430""#);
    assert_eq!(
      serde_json::from_str::<TimestampMs>("1797304285430").unwrap(),
      ms
    );

    let sec: TimestampSec = serde_json::from_str("1797304285").unwrap();
    assert_eq!(serde_json::to_string(&sec).unwrap(), "1797304285");
    assert_eq!(
      serde_json::from_str::<TimestampSec>(r#""1797304285""#).unwrap(),
      sec
    );
  }

  #[test]
  fn margin_mode_depth_level_and_ws_data_type_serde() {
    assert_eq!(
      serde_json::from_str::<MarginMode>(r#""0""#).unwrap(),
      MarginMode::Cross
    );
    assert_eq!(
      serde_json::from_str::<MarginMode>("1").unwrap(),
      MarginMode::Isolated
    );
    assert_eq!(
      serde_json::from_str::<MarginMode>(r#""CROSS""#).unwrap(),
      MarginMode::Cross
    );
    assert_eq!(
      serde_json::to_string(&MarginMode::Isolated).unwrap(),
      r#""1""#
    );

    assert_eq!(
      serde_json::from_str::<DepthLevel>("15").unwrap(),
      DepthLevel::L15
    );
    assert_eq!(
      serde_json::from_str::<DepthLevel>(r#""200""#).unwrap(),
      DepthLevel::L200
    );
    assert_eq!(serde_json::to_string(&DepthLevel::L15).unwrap(), "15");

    assert_eq!(
      serde_json::from_str::<WsDataType>(r#""Snapshot""#).unwrap(),
      WsDataType::Snapshot
    );
    assert_eq!(
      serde_json::from_str::<WsDataType>(r#""changed""#).unwrap(),
      WsDataType::Changed
    );
    assert_eq!(
      serde_json::from_str::<WsDataType>(r#""Changed""#).unwrap(),
      WsDataType::Changed
    );
  }

  #[test]
  fn empty_serde_behavior() {
    assert_eq!(serde_json::from_str::<Empty>("null").unwrap(), Empty);
    assert_eq!(serde_json::from_str::<Empty>("{}").unwrap(), Empty);
    assert_eq!(serde_json::to_string(&Empty).unwrap(), "{}");

    #[cfg(feature = "strict-serde")]
    assert!(serde_json::from_str::<Empty>(r#"{"unexpected": 1}"#).is_err());

    #[cfg(not(feature = "strict-serde"))]
    assert_eq!(
      serde_json::from_str::<Empty>(r#"{"unexpected": 1}"#).unwrap(),
      Empty
    );
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
mod alloc_tests {
  use std::{format, string::String};

  use crate::{
    AccountStatus, ApiError, ApiResponse, CensorStatus, ClientOrderId, ClientTransferId, CoinName,
    CollateralTransactionType, ContractId, ContractName, Decimal, DepthLevel, EnvelopeError,
    EvmAddress, HexData, InvalidEvmAddressError, InvalidHexDataError, KlineInterval,
    KlinePriceType, OrderStatus, OrderType, PageData, PageOffset, PositionTransactionType,
    ResponseCode, SessionId, ThinVec, TicketId, TimeInForce, TimestampMs, TransferReason,
    TransferStatus, Utf8Bytes, WsTradeEventKind,
    rest::private::asset::{SubmitAssetFlowRequest, UnifiedAssetAttempt},
    ws::{
      PRIVATE_WS_PATH, PUBLIC_WS_PATH, WS_MAINNET_BASE_URL, WsChannel, WsClientMessage, WsPing,
      WsPong, WsSubscribeRequest,
    },
  };

  #[test]
  fn string_ids_and_hex_validation() {
    let cname = ContractName::from_static("BTCUSDC");
    assert_eq!(cname.as_str(), "BTCUSDC");
    assert_eq!(cname, "BTCUSDC");
    assert_eq!(CoinName::from("USDC").as_str(), "USDC");
    assert_eq!(ClientOrderId::from(String::from("ord-1")).as_str(), "ord-1");
    assert_eq!(ClientTransferId::from("tx-1").as_str(), "tx-1");
    assert_eq!(SessionId::from("sid-1").as_str(), "sid-1");
    assert_eq!(TicketId::from("ticket-1").as_str(), "ticket-1");
    assert_eq!(PageOffset::from("cursor-1").as_str(), "cursor-1");

    let valid_addr = EvmAddress::try_new(EvmAddress::ZERO_STR).unwrap();
    assert!(valid_addr.is_valid());
    let native = EvmAddress::try_new(EvmAddress::NATIVE_TOKEN_STR).unwrap();
    assert!(native.is_valid());
    assert_eq!(
      EvmAddress::try_new("0x1234"),
      Err(InvalidEvmAddressError::new())
    );
    assert_eq!(
      EvmAddress::try_new("1234567890123456789012345678901234567890"),
      Err(InvalidEvmAddressError::new())
    );

    let hex = HexData::try_new("0xdeadbeef").unwrap();
    assert!(hex.is_valid());
    assert!(HexData::try_new("abcd1234").is_ok());
    assert_eq!(HexData::try_new("0x"), Err(InvalidHexDataError::new()));
    assert_eq!(HexData::try_new("0xzz"), Err(InvalidHexDataError::new()));
  }

  #[test]
  fn open_enums_known_and_other_variants() {
    assert_eq!(ResponseCode::from("SUCCESS"), ResponseCode::Success);
    assert!(ResponseCode::from("FUTURE_CODE").is_other());
    assert_eq!(
      ResponseCode::from(Utf8Bytes::from_static("FUTURE_CODE")),
      "FUTURE_CODE"
    );

    assert_eq!(TimeInForce::from("GTC"), TimeInForce::GoodTilCancel);
    assert_eq!(
      TimeInForce::from("GOOD_TIL_CANCEL"),
      TimeInForce::GoodTilCancel
    );
    assert_eq!(TimeInForce::from("IOC"), TimeInForce::ImmediateOrCancel);
    assert_eq!(TimeInForce::from("FOK"), TimeInForce::FillOrKill);
    assert_eq!(TimeInForce::from("POST_ONLY"), TimeInForce::PostOnly);
    assert_eq!(TimeInForce::GoodTilCancel.as_str(), "GOOD_TIL_CANCEL");

    assert_eq!(OrderType::from("STOP_MARKET"), OrderType::StopMarket);
    assert_eq!(OrderStatus::from("UNTRIGGERED"), OrderStatus::Untriggered);
    assert_eq!(AccountStatus::from("NORMAL"), AccountStatus::Normal);
    assert_eq!(
      CollateralTransactionType::from("POSITION_FUNDING"),
      CollateralTransactionType::PositionFunding
    );
    assert_eq!(
      PositionTransactionType::from("FUNDING_SETTLEMENT"),
      PositionTransactionType::FundingSettlement
    );
    assert_eq!(CensorStatus::from("L2_APPROVED"), CensorStatus::L2Approved);
    assert_eq!(
      TransferReason::from("USER_TRANSFER"),
      TransferReason::UserTransfer
    );
    assert_eq!(
      TransferStatus::from("SUCCESS_CENSOR_SUCCESS"),
      TransferStatus::SuccessCensorSuccess
    );
    assert_eq!(
      WsTradeEventKind::from("ORDER_UPDATE"),
      WsTradeEventKind::OrderUpdate
    );
  }

  #[test]
  fn api_response_page_data_and_thin_vec_refcounting() {
    let ok = ApiResponse::ok(42_u64);
    assert!(ok.is_success());
    assert!(!ok.is_error());
    assert_eq!(ok.into_data().unwrap(), 42);

    let err_resp = ApiResponse::<u64>::err(
      ResponseCode::SignatureError,
      Some(Utf8Bytes::from_static("bad signature")),
    );
    assert!(err_resp.is_error());
    let err = err_resp.into_data().unwrap_err();
    assert!(err.is_api());
    let api_err: ApiError = *err.unwrap_api();
    assert!(format!("{api_err}").contains("SIGNATURE_ERROR"));
    assert!(format!("{api_err}").contains("bad signature"));
    assert!(EnvelopeError::from(api_err).is_api());
    assert!(core::mem::size_of::<EnvelopeError>() <= 2 * core::mem::size_of::<usize>());

    let missing = ApiResponse::<u64>::err(ResponseCode::Success, None);
    assert_eq!(missing.into_data(), Err(EnvelopeError::MissingData));

    #[cfg(target_has_atomic = "ptr")]
    {
      let items = ThinVec::from([1_u32, 2, 3]);
      let cloned = items.clone();
      assert_eq!(items.strong_count(), 2);
      assert!(ThinVec::ptr_eq(&items, &cloned));
      let page = PageData::new(items, Some(PageOffset::from_static("next-cursor")));
      assert!(page.has_next_page());
      let (vec, cursor) = page.into_parts();
      assert_eq!(vec.as_slice(), &[1, 2, 3]);
      assert_eq!(cursor.unwrap().as_str(), "next-cursor");
    }
    #[cfg(not(target_has_atomic = "ptr"))]
    {
      let page = PageData::new(
        ThinVec::<u32>::empty(),
        Some(PageOffset::from_static("next-cursor")),
      );
      assert!(page.has_next_page());
      let (vec, cursor) = page.into_parts();
      assert!(vec.is_empty());
      assert_eq!(cursor.unwrap().as_str(), "next-cursor");
    }
  }

  #[test]
  fn ws_channels_and_secret_debug_redaction() {
    assert_eq!(
      WS_MAINNET_BASE_URL,
      "wss://edgex-quote-prod-v2.edgex.exchange"
    );
    assert_eq!(PUBLIC_WS_PATH, "/api/v1/public/ws");
    assert_eq!(PRIVATE_WS_PATH, "/api/v1/private/ws");

    let cid = ContractId::new(30_000_001);
    assert_eq!(WsChannel::Metadata.channel_name(), "metadata");
    assert_eq!(WsChannel::Ticker(cid).channel_name(), "ticker.30000001");
    assert_eq!(WsChannel::TickerAll1s.channel_name(), "ticker.all.1s");
    assert_eq!(
      WsChannel::depth(cid, DepthLevel::L15).channel_name(),
      "depth.30000001.15"
    );
    assert_eq!(WsChannel::Trades(cid).channel_name(), "trades.30000001");
    assert_eq!(
      WsChannel::kline(KlinePriceType::LastPrice, cid, KlineInterval::Minute1).channel_name(),
      "kline.LAST_PRICE.30000001.MINUTE_1"
    );
    assert_eq!(
      WsChannel::FundingRate(cid).channel_name(),
      "fundingRate.30000001"
    );
    assert_eq!(WsChannel::FundingRateAll.channel_name(), "fundingRate.all");

    let req = WsChannel::Ticker(cid).to_subscribe_request();
    assert_eq!(req.wire_type(), "subscribe");
    let unsub_req = WsSubscribeRequest::unsubscribe("metadata");
    assert!(unsub_req.is_unsubscribe());
    assert_eq!(unsub_req.wire_type(), "unsubscribe");
    let client_msg = WsClientMessage::from(req);
    assert!(client_msg.is_subscribe());

    let ping = WsPing::new(TimestampMs::new(1_773_833_240_000));
    let pong = WsPong::from_ping(&ping);
    assert_eq!(pong.time(), ping.time());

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
    let submit = SubmitAssetFlowRequest::new(attempt, HexData::from_static("0xabcd"))
      .with_privy_identity_token(Utf8Bytes::from_static("secret-privy-jwt-token"));
    let dbg = format!("{submit:?}");
    assert!(dbg.contains("[REDACTED]"));
    assert!(!dbg.contains("secret-privy-jwt-token"));
  }
}

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
mod serde_wire_tests {
  use crate::{
    AccountId, ApiResponse, ClientOrderId, ClientTransferId, CoinId, ContractId, Decimal,
    DepthLevel, DepthType, Empty, EnvelopeError, EvmAddress, FillDirection, HexData, HexU64,
    HexU128, KlineInterval, KlinePriceType, MarginMode, Nonce, OrderId, OrderSide, OrderStatus,
    OrderType, PageData, ResponseCode, ResponseEnvelope, SessionId, ThinVec, TimeInForce,
    TimestampMs, TimestampSec, TransferReason, TransferStatus, Utf8Bytes, WsDataType,
    WsTradeEventKind,
    rest::{
      meta::{MetaData, ServerTime},
      private::{
        account::{
          AccountAsset, AccountAssetSnapshot, AccountInfo, CollateralTransaction, DeleverageLight,
          PositionOrderPage, PositionTerm, PositionTransaction, SetMarginModeRequest,
          UpdateLeverageRequest,
        },
        asset::{
          AssetFlowAttemptRequest, AssetFlowFee, DepositTxData, Eip712TypedDataResponse,
          GetDepositDataRequest, SubmitAssetFlowRequest, SubmitAssetFlowResponse,
          UnifiedAssetAttempt,
        },
        order::{
          CancelAllOrderRequest, CancelOrderByClientOrderIdRequest, CancelOrderByIdRequest,
          CancelOrderResult, CreateOrderRequest, CreateOrderResponse, MaxCreateOrderSize,
          MaxCreateOrderSizeRequest, OpenTpSl, Order, OrderFill,
        },
        transfer::{
          BatchTransferAvailableAmount, CreateTransferOutResponse, DepositRecord,
          TransferAvailableAmount, TransferIn, TransferOut, TransferRequest, WithdrawRecord,
          WithdrawRequest,
        },
      },
      quote::{FundingRate, Kline, MarketStatus, MultiContractKline, OrderBook, Ticker},
    },
    ws::{
      QuoteEventContent, QuoteEventPayload, TypedQuoteEvent, WsClientMessage, WsConnected, WsError,
      WsPing, WsPong, WsPrivateMessage, WsPublicMessage, WsSubscribeRequest, WsSubscribed,
      WsUnsubscribed,
    },
  };

  #[test]
  fn live_server_time_fixture() {
    let raw = r#"{"code":"SUCCESS","data":{"timeMillis":"1797304285430"},"errorParam":null,"msg":null,"requestTime":"1797304285430","responseTime":"1797304285430","traceId":""}"#;
    let env: ResponseEnvelope<ServerTime> = serde_json::from_str(raw).unwrap();
    assert!(env.is_success());
    assert_eq!(
      env.request_time(),
      Some(TimestampMs::new(1_797_304_285_430))
    );
    let st = env.into_data().unwrap();
    assert_eq!(st.time_millis(), TimestampMs::new(1_797_304_285_430));
  }

  #[test]
  fn live_metadata_fixture() {
    let raw = r#"{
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
          {"assetId":"0x2ce625e94458d39dd0bf3b45a843544dd4a14b8169045a3a3d15aa564b936c5","coinId":"1000","coinName":"USDC","iconUrl":"https://static.edgex.exchange/icons/coin/USDC.png","resolution":"0xf4240","showStepSize":"0.0001","stepSize":"0.000001"},
          {"assetId":null,"coinId":"1001","coinName":"BTC","iconUrl":"https://static.edgex.exchange/icons/coin/BTC.png","resolution":null,"showStepSize":"0.001","stepSize":"0.001"}
        ],
        "contractList":[
          {
            "baseCoinId":"1001","contractId":"30000001","contractName":"BTCUSDC",
            "defaultLeverage":"10","defaultMakerFeeRate":"0.0004","defaultTakerFeeRate":"0.00045",
            "displayDigitMerge":"0.1,1,5,10","displayHotIcon":true,"displayMaxLeverage":"100",
            "displayMinLeverage":"1","displayNewIcon":false,"enableBoosterCredit":true,
            "enableDisplay":true,"enableOpenPosition":true,"enableTrade":true,
            "fundingImpactMarginNotional":"10","fundingInterestRate":"0.0003",
            "fundingMaxRate":"0.004","fundingMinRate":"-0.004",
            "fundingQuoteImpactMarginNotional":"10","fundingRateIntervalMin":"240",
            "isFx":false,"isStock":false,"liquidateFeeRate":"0.01",
            "matchServerName":"edgex-match-server","maxMarketPositionSize":"500",
            "maxOrderBuyPriceRatio":"0.2","maxOrderSize":"100","maxPositionSize":"1000",
            "minOrderSellPriceRatio":"0.2","minOrderSize":"0.001","openSizeReduceRatio":"0.99",
            "oraclePriceQuorum":"1","oraclePriceSignedAssetIds":["BTCUSD"],
            "oraclePriceSigners":["0xb50cbeba205ddb685db2497eaea07f31a18a53ad"],
            "quoteCoinId":"1000","resolution":"10000000000",
            "riskTierList":[
              {"maintenanceMarginRate":"0.005","maxLeverage":"100","positionValueUpperBound":"500000","risk":"21474836","tier":1,"upperBound":"2147483648000000000000"},
              {"maintenanceMarginRate":"0.0833","maxLeverage":"6","positionValueUpperBound":"79228162514264337593543","risk":"357770775","tier":5,"upperBound":"340282366920938463463374607431768211455"}
            ],
            "stepSize":"0.001","syntheticAssetId":"0x425443555344430000000000000000",
            "tickSize":"0.1","tpslSpreadProtectionThreshold":"0.05"
          },
          {
            "baseCoinId":"1010","contractId":"30000010","contractName":"SPYUSDC",
            "defaultLeverage":"10","defaultMakerFeeRate":"0.0004","defaultTakerFeeRate":"0.00045",
            "displayDigitMerge":"0.01,0.02,0.05,0.1","displayHotIcon":false,"displayMaxLeverage":"20",
            "displayMinLeverage":"1","displayNewIcon":false,"enableBoosterCredit":false,
            "enableDisplay":true,"enableOpenPosition":true,"enableTrade":true,
            "fundingImpactMarginNotional":"10","fundingInterestRate":"0.0003",
            "fundingMaxRate":"0.004","fundingMinRate":"-0.004",
            "fundingQuoteImpactMarginNotional":"10","fundingRateIntervalMin":"240",
            "isFx":false,"isStock":true,"liquidateFeeRate":"0.01",
            "matchServerName":"edgex-match-server","maxMarketPositionSize":"50",
            "maxOrderBuyPriceRatio":"0.2","maxOrderSize":"100","maxPositionSize":"400",
            "minOrderSellPriceRatio":"0.2","minOrderSize":"0.01","openSizeReduceRatio":"0.99",
            "oraclePriceQuorum":"1","oraclePriceSignedAssetIds":["SPYUSD"],
            "oraclePriceSigners":["0xb50cbeba205ddb685db2497eaea07f31a18a53ad"],
            "quoteCoinId":"1000","resolution":"10000000000",
            "riskTierList":[
              {"maintenanceMarginRate":"0.025","maxLeverage":"20","positionValueUpperBound":"200000","risk":"107374182","tier":1,"upperBound":"858993459200000000000"}
            ],
            "stepSize":"0.001","syntheticAssetId":"0x535059555344430000000000000000",
            "tickSize":"0.01","tpslSpreadProtectionThreshold":"0.05"
          }
        ],
        "multiChain":{
          "chainList":[
            {
              "appRpcUrl":"https://edge-rpc.example.invalid","blockTime":"12","cctpDomain":"28",
              "cctpMessageTransmitter":"0x5b61381Fc9e58E70EfC13a4A97516997019198ee",
              "cctpMinFinalitythreshold":"1000","cctpResolvedMaxFee":"1.5","cctpTarget":null,
              "cctpTokenMessenger":"0x98706A006bc632Df31CAdFCBD43F38887ce2ca5c",
              "cctpVaultRelayer":"0x449ab3B7AAc57C2695E359f422365C726ED1ED0a",
              "chain":"Edge","chainIconUrl":"https://static.edgex.exchange/icons/coin/EDGEX.png",
              "chainId":"3343","gasToken":"ETH",
              "loadingzoneAddress":"0x0000000000000000000000000000000000000000",
              "rpcUrl":"https://edge-rpc.example.invalid",
              "tokenList":[{"coinId":"1000","decimals":"6","depositEnable":true,"depositType":"NORMAL","iconUrl":"https://static.edgex.exchange/icons/coin/USDC.png","minDepositSize":"10","minWithdrawSize":"2","token":"USDC","tokenAddress":"0x98d2919b9A214E6Fa5384AC81E6864bA686Ad74c","withdrawEnable":true,"withdrawFeeRate":"0","withdrawMinFee":"1"}],
              "txConfirm":"10","vaultAddress":"0x4b1e12Fbee329d462eFCAe43E3fE52110C923717",
              "webTxUrl":"https://edge-explorer.example.invalid/tx/"
            },
            {
              "appRpcUrl":"https://eth-rpc.example.invalid","blockTime":"12","cctpDomain":"0",
              "cctpMessageTransmitter":"0x81D40F21F12A8F0E3252Bccb954D722d4c464B64",
              "cctpMinFinalitythreshold":"1000","cctpResolvedMaxFee":"1","cctpTarget":null,
              "cctpTokenMessenger":"0x28b5a0e9C621a5BadaA536219b3a228C8168cf5d",
              "cctpVaultRelayer":"","chain":"Ethereum",
              "chainIconUrl":"https://static.edgex.exchange/icons/logo/ethereum.svg",
              "chainId":"1","gasToken":"ETH","loadingzoneAddress":"",
              "rpcUrl":"https://eth-rpc.example.invalid",
              "tokenList":[{"coinId":"1000","decimals":"6","depositEnable":true,"depositType":"CCTP","iconUrl":"https://static.edgex.exchange/icons/coin/USDC.png","minDepositSize":"10","minWithdrawSize":"2","token":"USDC","tokenAddress":"0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48","withdrawEnable":true,"withdrawFeeRate":"0","withdrawMinFee":"1"}],
              "txConfirm":"10","vaultAddress":"","webTxUrl":"https://etherscan.io/tx/"
            }
          ]
        },
        "campaign":{"rewardCoinList":[{"coinId":"2","coinName":"USDC","displayStepSize":"0.1","sortOrder":0}]},
        "copyTrade":{
          "copySignerAddress":"0x77547038790bC7fF3c546fF3EAA80ac03aEeed15",
          "defaultMaxSlippage":null,"filterContracts":["30000001"],
          "fundingSignerPermissions":"0x02","leverageMax":100,"leverageMin":1,
          "maxFixedAmount":null,"maxRunningRelationships":50,
          "minFixedAmount":"10","minInvestAmount":"10","minProportionalOrderAmount":"1",
          "selectableContracts":["30000001"],"showFollowerCount":true,
          "slippageMax":"5","slippageMin":"0.1",
          "tradingKeyPermissions":"0x20","tradingSignerPermissions":"0x7a"
        }
      },
      "errorParam":null,"msg":null,"requestTime":"1797304286064","responseTime":"1797304286067","traceId":""
    }"#;

    let env: ApiResponse<MetaData> = serde_json::from_str(raw).unwrap();
    let meta = env.into_data().unwrap();
    assert_eq!(meta.global().chain_id(), Some(HexU64::new(3343)));
    assert_eq!(meta.global().effective_chain_id(), Some(HexU64::new(3343)));
    assert_eq!(meta.global().collateral_coin_id(), Some(CoinId::new(1000)));
    assert_eq!(meta.coin_list().len(), 2);
    assert_eq!(
      meta.coin_list()[0].resolution(),
      Some(HexU64::new(1_000_000))
    );
    assert!(meta.coin_list()[1].asset_id().is_none());
    assert_eq!(meta.contract_list().len(), 2);
    assert_eq!(
      meta.contract_list()[0].contract_id(),
      ContractId::new(30_000_001)
    );
    assert_eq!(
      meta.contract_list()[0].risk_tier_list()[1].upper_bound(),
      Some(HexU128::new(u128::MAX))
    );
    assert_eq!(meta.contract_list()[1].is_stock(), Some(true));
    let chains = meta.multi_chain().unwrap().chain_list();
    assert_eq!(chains.len(), 2);
    assert_eq!(chains[0].cctp_min_finality_threshold(), Some(1000));
    assert!(chains[1].vault_address().is_none());
    assert!(chains[1].loading_zone_address().is_none());
    assert!(chains[1].cctp_vault_relayer().is_none());
    assert_eq!(meta.campaign().unwrap().reward_coin_list().len(), 1);
    assert!(meta.copy_trade().unwrap().default_max_slippage().is_none());
  }

  #[test]
  fn live_ticker_depth_kline_market_status_and_funding_fixtures() {
    let ticker_raw = r#"{"code":"SUCCESS","data":[{"close":"45338.4","contractId":"30000001","contractName":"BTCUSDC","endTime":"1797303600000","fundingRate":"0.00005000","fundingTime":"1797292800000","high":"47845.2","highTime":"1797215983544","indexPrice":"45362.0749329246","lastPrice":"45338.4","low":"45013.3","lowTime":"1797288490205","markPrice":"45326.661462682909530416","nextFundingTime":"1797307200000","open":"47620.5","openInterest":"2468.873","oraclePrice":"45326.661462682909530416","priceChange":"-2282.1","priceChangePercent":"-0.047922","size":"3723.372","startTime":"1797215400000","trades":"104459","value":"172860350.5195"}],"errorParam":null,"msg":null,"requestTime":"1797304287282","responseTime":"1797304287283","traceId":""}"#;
    let tickers = serde_json::from_str::<ApiResponse<ThinVec<Ticker>>>(ticker_raw)
      .unwrap()
      .into_data()
      .unwrap();
    assert_eq!(tickers.len(), 1);
    assert_eq!(tickers[0].trades(), 104_459);
    assert_eq!(
      tickers[0].mark_price().unwrap(),
      Decimal::from_str_exact("45326.661462682909530416").unwrap()
    );
    assert!(tickers[0].best_bid_price().is_none());
    assert!(tickers[0].best_ask_price().is_none());

    let depth_raw = r#"{"code":"SUCCESS","data":[{"asks":[{"price":"45339.9","size":"1.233"},{"price":"45340.0","size":"1.348"}],"bids":[{"price":"45339.2","size":"1.356"},{"price":"45339.1","size":"1.385"}],"contractId":"30000001","contractName":"BTCUSDC","depthType":"SNAPSHOT","endVersion":"3613758414","level":15,"startVersion":"3613758351"}],"errorParam":null,"msg":null,"requestTime":"1797304288105","responseTime":"1797304288105","traceId":""}"#;
    let books = serde_json::from_str::<ApiResponse<ThinVec<OrderBook>>>(depth_raw)
      .unwrap()
      .into_data()
      .unwrap();
    assert_eq!(books[0].depth_type(), DepthType::Snapshot);
    assert_eq!(
      books[0].best_bid().unwrap().price(),
      Decimal::from_str_exact("45339.2").unwrap()
    );
    assert_eq!(
      books[0].best_ask().unwrap().price(),
      Decimal::from_str_exact("45339.9").unwrap()
    );

    let kline_raw = r#"{"code":"SUCCESS","data":{"dataList":[{"close":"45321.3","contractId":"30000001","contractName":"BTCUSDC","high":"45323.1","klineId":"2061584383781442558","klineTime":"1797304200000","klineType":"MINUTE_1","low":"45272.1","makerBuySize":"0.903","makerBuyValue":"40902.2383","open":"45272.1","priceType":"LAST_PRICE","size":"1.520","trades":"74","value":"68857.2314"}],"nextPageOffsetData":"08E081B3BDA73410FDA7A4AEB0828ECE1C"},"errorParam":null,"msg":null,"requestTime":"1797304289183","responseTime":"1797304289184","traceId":""}"#;
    let kline_page = serde_json::from_str::<ApiResponse<PageData<Kline>>>(kline_raw)
      .unwrap()
      .into_data()
      .unwrap();
    assert!(kline_page.has_next_page());
    assert_eq!(
      kline_page.data_list()[0].kline_type(),
      KlineInterval::Minute1
    );
    assert_eq!(
      kline_page.data_list()[0].price_type(),
      KlinePriceType::LastPrice
    );

    let multi_raw = r#"{"code":"SUCCESS","data":[{"contractId":"30000001","klineList":[{"close":"45321.3","contractId":"30000001","contractName":"BTCUSDC","high":"45323.1","klineId":"2061584383781442558","klineTime":"1797304200000","klineType":"MINUTE_1","low":"45272.1","makerBuySize":"0.903","makerBuyValue":"40902.2383","open":"45272.1","priceType":"LAST_PRICE","size":"1.520","trades":"74","value":"68857.2314"}]}],"errorParam":null,"msg":null,"requestTime":"1797304289840","responseTime":"1797304289841","traceId":""}"#;
    let multi = serde_json::from_str::<ApiResponse<ThinVec<MultiContractKline>>>(multi_raw)
      .unwrap()
      .into_data()
      .unwrap();
    assert_eq!(multi[0].kline_list().len(), 1);
    let legacy_multi = r#"{"contractId":"30000001","dataList":[]}"#;
    let parsed_legacy: MultiContractKline = serde_json::from_str(legacy_multi).unwrap();
    assert!(parsed_legacy.kline_list().is_empty());

    let status_raw = r#"{"code":"SUCCESS","data":{"contractId":0,"force":false,"limitHighPrice":"0","limitLowPrice":"0","markPrice":"0","status":true},"errorParam":null,"msg":null,"requestTime":"1797304290330","responseTime":"1797304290330","traceId":""}"#;
    let status = serde_json::from_str::<ApiResponse<MarketStatus>>(status_raw)
      .unwrap()
      .into_data()
      .unwrap();
    assert_eq!(status.contract_id(), ContractId::new(0));
    assert!(status.status());
    let reencoded = serde_json::to_string(&status).unwrap();
    assert!(reencoded.contains(r#""contractId":0"#));

    let funding_page_raw = r#"{"code":"SUCCESS","data":{"dataList":[{"avgPremiumIndex":"-0.00015549","contractId":"30000001","forecastFundingRate":"","fundingIndex":"45307.11805826056892953","fundingRate":"0.00005000","fundingRateIntervalMin":"240","fundingTime":"1797292800000","fundingTimestamp":"1797304260000","impactAskPrice":"45324.6","impactBidPrice":"45323.7","impactMarginNotional":"100","indexPrice":"45343.8365169536","interestRate":"0.0003","isSettlement":false,"markPrice":"45307.11805826056892953","oraclePrice":"45307.11805826056892953","predictedFundingRate":"0.00005000","premiumIndex":"-0.00010605","premiumIndexTimestamp":"1797304260000","previousFundingRate":"0.00005000","previousFundingTimestamp":"1797292740000"}],"nextPageOffsetData":""},"errorParam":null,"msg":null,"requestTime":"1797304291553","responseTime":"1797304291554","traceId":""}"#;
    let funding_page = serde_json::from_str::<ApiResponse<PageData<FundingRate>>>(funding_page_raw)
      .unwrap()
      .into_data()
      .unwrap();
    assert!(!funding_page.has_next_page());
    assert!(
      funding_page.data_list()[0]
        .forecast_funding_rate()
        .is_none()
    );
    assert!(!funding_page.data_list()[0].is_settlement());
  }

  #[test]
  fn api_error_envelope_with_mixed_error_param() {
    let raw = r#"{"code":"INVALID_PARAMETER","data":null,"errorParam":{"field":"size","min":0.001,"limit":10,"retry":false,"empty":null},"msg":"order size too small","requestTime":"1797304291553","responseTime":"1797304291554","traceId":"tr-99"}"#;
    let env: ApiResponse<Empty> = serde_json::from_str(raw).unwrap();
    assert!(env.is_error());
    let err = env.into_data().unwrap_err();
    match err {
      EnvelopeError::Api(api) => {
        assert_eq!(api.code(), &ResponseCode::InvalidParameter);
        assert_eq!(api.msg(), Some("order size too small"));
        assert_eq!(api.trace_id(), Some("tr-99"));
        let params = api.error_param().unwrap();
        assert_eq!(
          params
            .get(&Utf8Bytes::from_static("field"))
            .unwrap()
            .as_str(),
          "size"
        );
        assert_eq!(
          params
            .get(&Utf8Bytes::from_static("limit"))
            .unwrap()
            .as_str(),
          "10"
        );
        assert_eq!(
          params
            .get(&Utf8Bytes::from_static("retry"))
            .unwrap()
            .as_str(),
          "false"
        );
        assert_eq!(
          params
            .get(&Utf8Bytes::from_static("empty"))
            .unwrap()
            .as_str(),
          ""
        );
      }
      other => panic!("unexpected error variant: {other:?}"),
    }
  }

  #[test]
  fn private_account_order_transfer_and_asset_fixtures() {
    let acc_asset_raw = r#"{
      "account":{"id":"729074578726322703","userId":"600162890833461506","clientAccountId":"main","status":"NORMAL","contractIdToTradeSetting":{"30000001":{"isSetFeeRate":false,"takerFeeRate":"","makerFeeRate":"","isSetMaxLeverage":true,"maxLeverage":"20"}},"createdTime":"1773826958034","updatedTime":"1773832101293"},
      "collateralList":[{"coinId":"1000","amount":"83.512690","cumDepositAmount":"160.000000","updatedTime":"1773832800161"}],
      "positionList":[{"contractId":"30000001","openSize":"0.03","openValue":"1360.20","fundingFee":"-0.000289","marginMode":"0","updatedTime":"1773832690744"}],
      "positionAssetList":[{"contractId":"30000001","positionValue":"1360.20","initialMarginRequirement":"136.02","maintenanceMargin":"6.80","unrealizePnl":"12.34"}],
      "collateralAssetModelList":[{"coinId":"1000","availableAmount":"70.00","totalEquity":"95.85"}],
      "oraclePriceList":[{"contractId":"30000001","priceType":"ORACLE_PRICE","priceValue":"45350.0","createdTime":"1773832800000"}],
      "markPriceList":[{"contractId":"30000001","priceType":"MARK_PRICE","priceValue":"45350.0","createdTime":"1773832800000"}]
    }"#;
    let asset: AccountAsset = serde_json::from_str(acc_asset_raw).unwrap();
    assert_eq!(
      asset.account().unwrap().id(),
      AccountId::new(729_074_578_726_322_703)
    );
    let setting = asset
      .account()
      .unwrap()
      .contract_id_to_trade_setting()
      .unwrap()
      .get(&ContractId::new(30_000_001))
      .unwrap();
    assert!(setting.taker_fee_rate().is_none());
    assert_eq!(setting.max_leverage(), Some(Decimal::from(20_u32)));
    assert_eq!(
      asset.position_list()[0].margin_mode(),
      Some(MarginMode::Cross)
    );

    let snap: AccountAssetSnapshot = serde_json::from_str(
      r#"{"userId":"600162890833461506","accountId":"729074578726322703","coinId":"1000","timeTag":0,"snapshotTime":"1773832800000","totalEquity":"1000.50","termRealizePnl":"10.0","unrealizePnl":"5.5","totalRealizePnl":"100.0"}"#,
    )
    .unwrap();
    assert_eq!(
      snap.total_equity(),
      Decimal::from_str_exact("1000.50").unwrap()
    );

    let acc_info: AccountInfo = serde_json::from_str(
      r#"{"id":"729074578726322703","status":"NORMAL","signers":["0x64895bC7F897b523399D2b73db0e382020a62Ecb"]}"#,
    )
    .unwrap();
    assert_eq!(acc_info.signers().unwrap().len(), 1);

    let dl: DeleverageLight = serde_json::from_str(
      r#"{"positionContractIdToLightNumberMap":{"30000001":2},"deleverageLevel":"LOW"}"#,
    )
    .unwrap();
    assert_eq!(
      dl.position_contract_id_to_light_number_map()
        .unwrap()
        .get(&ContractId::new(30_000_001)),
      Some(&2)
    );
    assert_eq!(dl.deleverage_level(), Some("LOW"));

    let term: PositionTerm = serde_json::from_str(
      r#"{"userId":"600162890833461506","accountId":"729074578726322703","coinId":"1000","contractId":"30000001","termCount":1,"cumOpenSize":"0.1","cumOpenValue":"4500.0","cumOpenFee":"1.8","cumCloseSize":"0.1","cumCloseValue":"4550.25","cumCloseFee":"1.82","cumFundingFee":"-0.05","cumLiquidateFee":"0","createdTime":"1773826958034","updatedTime":"1773832101293","currentLeverage":"10"}"#,
    )
    .unwrap();
    assert_eq!(term.term_count(), 1);
    assert_eq!(term.current_leverage(), Some(Decimal::from(10_u32)));

    let pos_orders: PositionOrderPage = serde_json::from_str(
      r#"{"page":1,"pageSize":20,"total":1,"orderList":[{"id":"729107150223180559","userId":"600162890833461506","accountId":"729074578726322703","coinId":"1000","contractId":"30000001","type":"LIMIT","side":"BUY","price":"45000.0","size":"0.01","unfillSize":"0.01","executedSize":"0","executedValue":"0","executedFee":"0","executedAvgPrice":"0","status":"OPEN","timeInForce":"GTC","expireTime":"1798500000000","clientOrderId":"cl-1","reduceOnly":false,"postOnly":false,"hidden":false,"createdTime":"1773826958034","updatedTime":"1773832101293"}]}"#,
    )
    .unwrap();
    assert_eq!(pos_orders.total(), 1);
    assert_eq!(
      pos_orders.order_list()[0].time_in_force(),
      &TimeInForce::GoodTilCancel
    );

    let ptx: PositionTransaction = serde_json::from_str(
      r#"{"id":"729108951626416911","contractId":"30000001","type":"BUY_POSITION","deltaOpenSize":"0.01"}"#,
    )
    .unwrap();
    assert_eq!(ptx.contract_id(), Some(ContractId::new(30_000_001)));

    let ctx: CollateralTransaction = serde_json::from_str(
      r#"{"id":"729109036863062799","type":"TRANSFER_OUT","deltaAmount":"-1.000000","beforeAmount":"129.690336","transferOutId":"729109036640764687","censorStatus":"CENSOR_SUCCESS"}"#,
    )
    .unwrap();
    assert_eq!(
      ctx.delta_amount(),
      Some(Decimal::from_str_exact("-1.000000").unwrap())
    );

    let lev_req = UpdateLeverageRequest::new(
      AccountId::new(729_074_578_726_322_703),
      ContractId::new(30_000_001),
      Decimal::from(15_u32),
    );
    assert_eq!(
      serde_json::from_str::<UpdateLeverageRequest>(&serde_json::to_string(&lev_req).unwrap())
        .unwrap(),
      lev_req
    );

    let mm_req = SetMarginModeRequest::new(
      AccountId::new(729_074_578_726_322_703),
      ContractId::new(30_000_001),
      MarginMode::Isolated,
      Nonce::new(12345),
      TimestampMs::new(1_798_500_000_000),
      EvmAddress::from_static(EvmAddress::ZERO_STR),
      HexData::from_static("0xdeadbeef"),
    );
    let mm_json = serde_json::to_string(&mm_req).unwrap();
    assert!(mm_json.contains(r#""marginMode":"1""#));
    assert_eq!(
      serde_json::from_str::<SetMarginModeRequest>(&mm_json).unwrap(),
      mm_req
    );

    let tp = OpenTpSl::new()
      .with_trigger_price(Decimal::from(49_900_u32))
      .with_trigger_price_type(KlinePriceType::LastPrice)
      .with_price(Decimal::from(50_000_u32))
      .with_size(Decimal::from_str_exact("0.01").unwrap());
    let order_req = CreateOrderRequest::new(
      AccountId::new(729_074_578_726_322_703),
      ContractId::new(30_000_001),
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
    )
    .with_reduce_only(false)
    .with_is_set_open_tp(true)
    .with_open_tp(tp);
    let order_req_json = serde_json::to_string(&order_req).unwrap();
    assert_eq!(
      serde_json::from_str::<CreateOrderRequest>(&order_req_json).unwrap(),
      order_req
    );

    let created: CreateOrderResponse =
      serde_json::from_str(r#"{"orderId":"729107150223180559"}"#).unwrap();
    assert_eq!(created.order_id(), OrderId::new(729_107_150_223_180_559));

    #[cfg(target_has_atomic = "ptr")]
    let cancel_ids = ThinVec::from([OrderId::new(1), OrderId::new(2)]);
    #[cfg(not(target_has_atomic = "ptr"))]
    let cancel_ids = ThinVec::empty();
    let cancel_id =
      CancelOrderByIdRequest::new(AccountId::new(729_074_578_726_322_703), cancel_ids);
    assert_eq!(
      serde_json::from_str::<CancelOrderByIdRequest>(&serde_json::to_string(&cancel_id).unwrap())
        .unwrap(),
      cancel_id
    );
    #[cfg(target_has_atomic = "ptr")]
    let cancel_client_ids = ThinVec::from([ClientOrderId::from_static("cl-1")]);
    #[cfg(not(target_has_atomic = "ptr"))]
    let cancel_client_ids = ThinVec::empty();
    let cancel_cl = CancelOrderByClientOrderIdRequest::new(
      AccountId::new(729_074_578_726_322_703),
      cancel_client_ids,
    );
    assert_eq!(
      serde_json::from_str::<CancelOrderByClientOrderIdRequest>(
        &serde_json::to_string(&cancel_cl).unwrap()
      )
      .unwrap(),
      cancel_cl
    );
    let cancel_all = CancelAllOrderRequest::new(AccountId::new(729_074_578_726_322_703));
    assert_eq!(
      serde_json::from_str::<CancelAllOrderRequest>(&serde_json::to_string(&cancel_all).unwrap())
        .unwrap(),
      cancel_all
    );
    let cancel_res: CancelOrderResult =
      serde_json::from_str(r#"{"cancelResultMap":{"729107150223180559":"SUCCESS"}}"#).unwrap();
    assert_eq!(
      cancel_res
        .cancel_result_map()
        .get(&Utf8Bytes::from_static("729107150223180559")),
      Some(&ResponseCode::Success)
    );

    let max_req = MaxCreateOrderSizeRequest::new(
      AccountId::new(729_074_578_726_322_703),
      ContractId::new(30_000_001),
    )
    .with_price(Decimal::from(45_000_u32));
    assert_eq!(
      serde_json::from_str::<MaxCreateOrderSizeRequest>(&serde_json::to_string(&max_req).unwrap())
        .unwrap(),
      max_req
    );
    let max_res: MaxCreateOrderSize = serde_json::from_str(
      r#"{"maxBuySize":"1.5","maxSellSize":"1.4","ask1Price":"45340.0","bid1Price":"45339.0"}"#,
    )
    .unwrap();
    assert_eq!(
      max_res.max_buy_size(),
      Decimal::from_str_exact("1.5").unwrap()
    );

    let ord: Order = serde_json::from_str(
      r#"{"id":"729107150223180559","contractId":"30000001","side":"SELL","type":"STOP_MARKET","status":"FILLED","triggerPrice":"45100.00","cumMatchSize":"0.02","cumMatchValue":"902.0","cumMatchFee":"0.36","updatedTime":"1773833120256"}"#,
    )
    .unwrap();
    assert_eq!(ord.status(), &OrderStatus::Filled);

    let fill: OrderFill = serde_json::from_str(
      r#"{"id":"729108951626416911","orderId":"729107150223180559","fillSize":"0.02","fillValue":"902.0","fillFee":"0.36","fillPrice":"45100.0","direction":"TAKER","matchTime":"1773833120252"}"#,
    )
    .unwrap();
    assert_eq!(fill.direction(), Some(FillDirection::Taker));

    let xfer_req = TransferRequest::new(
      AccountId::new(1),
      CoinId::new(1000),
      Decimal::from(5_u32),
      AccountId::new(2),
      ClientTransferId::from_static("tx-1"),
      TransferReason::UserTransfer,
      Nonce::new(77),
      TimestampMs::new(1_798_500_000_000),
      HexData::from_static("0xabcd"),
    );
    assert_eq!(
      serde_json::from_str::<TransferRequest>(&serde_json::to_string(&xfer_req).unwrap()).unwrap(),
      xfer_req
    );
    let xfer_res: CreateTransferOutResponse =
      serde_json::from_str(r#"{"transferOutId":"729109036640764687"}"#).unwrap();
    assert_eq!(xfer_res.transfer_out_id().get(), 729_109_036_640_764_687);

    let avail: TransferAvailableAmount =
      serde_json::from_str(r#"{"availableAmount":"100.25"}"#).unwrap();
    assert_eq!(
      avail.available_amount(),
      Decimal::from_str_exact("100.25").unwrap()
    );

    let batch_avail: BatchTransferAvailableAmount = serde_json::from_str(
      r#"{"accountID2trnasferOutAvaliableAmountMap":{"729074578726322703":"100.25"},"totalCount":1,"successCount":1,"failedCount":0}"#,
    )
    .unwrap();
    assert_eq!(
      batch_avail
        .account_id_to_available_amount_map()
        .get(&AccountId::new(729_074_578_726_322_703)),
      Some(&Decimal::from_str_exact("100.25").unwrap())
    );
    assert_eq!(batch_avail.total_count(), 1);

    let tin: TransferIn = serde_json::from_str(
      r#"{"id":"729109036745622206","coinId":"1000","amount":"1.000000","status":"SUCCESS_L2_APPROVED"}"#,
    )
    .unwrap();
    assert_eq!(tin.status(), &TransferStatus::SuccessL2Approved);
    let tout: TransferOut = serde_json::from_str(
      r#"{"id":"729109036640764687","accountId":"729074578726322703","coinId":"1000","amount":"1.000000","receiverAccountId":"729108352151323326","clientTransferId":"870080323493747","transferReason":"USER_TRANSFER","status":"SUCCESS_CENSOR_SUCCESS","receiverTransferInId":"729109036745622206","collateralTransactionId":"729109036863062799","createdTime":"1773833140526","updatedTime":"1773833140579"}"#,
    )
    .unwrap();
    assert_eq!(tout.transfer_reason(), Some(&TransferReason::UserTransfer));

    let wd_req = WithdrawRequest::new(
      AccountId::new(1),
      CoinId::new(1000),
      Decimal::from(10_u32),
      EvmAddress::from_static(EvmAddress::ZERO_STR),
      ClientTransferId::from_static("wd-1"),
      Nonce::new(88),
      TimestampMs::new(1_798_500_000_000),
      HexData::from_static("0xabcd"),
    );
    assert_eq!(
      serde_json::from_str::<WithdrawRequest>(&serde_json::to_string(&wd_req).unwrap()).unwrap(),
      wd_req
    );
    let dep: DepositRecord = serde_json::from_str(
      r#"{"id":"101","coinId":"1000","amount":"100.0","chainId":"3343","txHash":"0x1234"}"#,
    )
    .unwrap();
    assert_eq!(dep.chain_id(), Some(HexU64::new(3343)));
    let wrec: WithdrawRecord = serde_json::from_str(
      r#"{"id":"102","coinId":"1000","amount":"50.0","fee":"1.0","ethAddress":"0x0000000000000000000000000000000000000000"}"#,
    )
    .unwrap();
    assert_eq!(wrec.fee(), Some(Decimal::from_str_exact("1.0").unwrap()));

    let attempt = UnifiedAssetAttempt::new(
      EvmAddress::from_static(EvmAddress::ZERO_STR),
      "perpv2",
      "729074578726322703",
      EvmAddress::from_static(EvmAddress::NATIVE_TOKEN_STR),
      Decimal::from(100_u32),
      Decimal::ZERO,
      "chain-42161",
      EvmAddress::ZERO_STR,
    )
    .with_client_withdraw_id(ClientTransferId::from_static("cw-1"))
    .with_expire_time(TimestampSec::new(1_798_500_000));
    let attempt_req = AssetFlowAttemptRequest::new(attempt.clone());
    assert_eq!(
      serde_json::from_str::<AssetFlowAttemptRequest>(
        &serde_json::to_string(&attempt_req).unwrap()
      )
      .unwrap(),
      attempt_req
    );
    let fee: AssetFlowFee = serde_json::from_str(r#"{"fee":"1.5"}"#).unwrap();
    assert_eq!(fee.fee(), Decimal::from_str_exact("1.5").unwrap());
    let dep_req = GetDepositDataRequest::new(attempt.clone());
    assert_eq!(
      serde_json::from_str::<GetDepositDataRequest>(&serde_json::to_string(&dep_req).unwrap())
        .unwrap(),
      dep_req
    );
    let tx_data: DepositTxData = serde_json::from_str(
      r#"{"chainId":42161,"to":"0x0000000000000000000000000000000000000000","data":"0xdeadbeef","value":"0"}"#,
    )
    .unwrap();
    assert_eq!(tx_data.chain_id(), HexU64::new(42161));
    let submit = SubmitAssetFlowRequest::new(attempt, HexData::from_static("0xabcd"));
    assert_eq!(
      serde_json::from_str::<SubmitAssetFlowRequest>(&serde_json::to_string(&submit).unwrap())
        .unwrap(),
      submit
    );
    let submit_res: SubmitAssetFlowResponse =
      serde_json::from_str(r#"{"flowId":"flow-123"}"#).unwrap();
    assert_eq!(submit_res.flow_id(), "flow-123");

    let eip712: Eip712TypedDataResponse = serde_json::from_str(
      r#"{"types":{"AssetFlowAttempt":{"fields":[{"name":"amount","type":"string"}]}},"primaryType":"AssetFlowAttempt","domain":{"name":"edgeX Asset Flow","version":"1","chainId":"3343","verifyingContract":"0xeeb3fb05cca17745cbdf193a9b16537efb68fac8"},"messageJson":"{\"amount\":\"100\"}"}"#,
    )
    .unwrap();
    assert_eq!(eip712.primary_type(), "AssetFlowAttempt");
    assert_eq!(eip712.domain().chain_id(), Some(HexU64::new(3343)));
  }

  #[test]
  fn live_public_ws_fixtures() {
    let connected_raw = r#"{"sid":"371619ee-b099-751a-74b1-b46e98606322","type":"connected"}"#;
    let connected: WsPublicMessage = serde_json::from_str(connected_raw).unwrap();
    assert_eq!(
      connected.unwrap_connected().sid().as_str(),
      "371619ee-b099-751a-74b1-b46e98606322"
    );

    let sub_raw = r#"{"type":"subscribed","channel":"ticker.30000001","request":"{\"type\": \"subscribe\", \"channel\": \"ticker.30000001\"}"}"#;
    let sub: WsPublicMessage = serde_json::from_str(sub_raw).unwrap();
    let sub_payload = sub.unwrap_subscribed();
    assert_eq!(sub_payload.channel(), "ticker.30000001");
    assert!(sub_payload.request().is_some());

    let unsub_raw = r#"{"type":"unsubscribed","channel":"ticker.30000001"}"#;
    let unsub: WsPublicMessage = serde_json::from_str(unsub_raw).unwrap();
    assert_eq!(unsub.unwrap_unsubscribed().channel(), "ticker.30000001");

    let ticker_snap = r#"{"type":"quote-event","channel":"ticker.30000001","content":{"channel":"ticker.30000001","data":[{"bestAskPrice":"45343.7","bestBidPrice":"45343.0","close":"45345.3","contractId":"30000001","contractName":"BTCUSDC","endTime":"1797303600000","fundingRate":"0.00005000","fundingTime":"1797292800000","high":"47845.2","highTime":"1797215983544","indexPrice":"45373.5024323257","lastPrice":"45345.3","low":"45013.3","lowTime":"1797288490205","markPrice":"45353.405843252045173415","marketOpen":true,"nextFundingTime":"1797307200000","open":"47620.5","openInterest":"2468.875","oraclePrice":"45353.405843252045173415","priceChange":"-2275.2","priceChangePercent":"-0.047777","size":"3727.878","startTime":"1797215400000","trades":"104681","value":"173064772.2164"}],"dataType":"Snapshot"}}"#;
    let ev = serde_json::from_str::<WsPublicMessage>(ticker_snap)
      .unwrap()
      .unwrap_quote_event();
    assert_eq!(ev.data_type(), WsDataType::Snapshot);
    let tickers = ev.into_payload().unwrap_ticker();
    assert_eq!(
      tickers[0].best_bid_price(),
      Some(Decimal::from_str_exact("45343.0").unwrap())
    );
    assert_eq!(
      tickers[0].best_ask_price(),
      Some(Decimal::from_str_exact("45343.7").unwrap())
    );
    assert_eq!(tickers[0].market_open(), Some(true));

    let depth_changed = r#"{"type":"quote-event","channel":"depth.30000001.15","content":{"channel":"depth.30000001.15","data":[{"asks":[{"price":"45343.7","size":"1.737"},{"price":"45345.3","size":"0"}],"bids":[{"price":"45343.0","size":"1.695"}],"contractId":"30000001","contractName":"BTCUSDC","depthType":"CHANGED","endVersion":"3613795940","level":15,"startVersion":"3613795800"}],"dataType":"changed"}}"#;
    let depth_ev = serde_json::from_str::<WsPublicMessage>(depth_changed)
      .unwrap()
      .unwrap_quote_event();
    assert_eq!(depth_ev.data_type(), WsDataType::Changed);
    let books = depth_ev.into_payload().unwrap_depth();
    assert_eq!(books[0].depth_type(), DepthType::Changed);
    assert_eq!(books[0].level(), DepthLevel::L15.as_u32());

    let trades_changed = r#"{"type":"quote-event","channel":"trades.30000001","content":{"channel":"trades.30000001","data":[{"contractId":"30000001","contractName":"BTCUSDC","isBestMatch":true,"isBuyerMaker":true,"makerOrderId":"827554773296219030","price":"45343.5","size":"0.004","takerOrderId":"827554773296220054","ticketId":"07773788-76e5-4acf-9b43-cba2c2db31aa","time":"1797304433180","value":"181.3740"}],"dataType":"changed"}}"#;
    let trades_ev = serde_json::from_str::<WsPublicMessage>(trades_changed)
      .unwrap()
      .unwrap_quote_event();
    assert_eq!(trades_ev.payload().len(), 1);
    assert!(trades_ev.into_payload().unwrap_trades()[0].is_buyer_maker());

    let kline_changed = r#"{"type":"quote-event","channel":"kline.LAST_PRICE.30000001.MINUTE_1","content":{"channel":"kline.LAST_PRICE.30000001.MINUTE_1","data":[{"close":"45343.5","contractId":"30000001","contractName":"BTCUSDC","high":"45375.4","klineId":"2061584383781442561","klineTime":"1797304380000","klineType":"MINUTE_1","low":"45335.8","makerBuySize":"0.292","makerBuyValue":"13243.8211","open":"45363.5","priceType":"LAST_PRICE","size":"0.555","trades":"55","value":"25173.7369"}],"dataType":"changed"}}"#;
    let kline_ev = serde_json::from_str::<WsPublicMessage>(kline_changed)
      .unwrap()
      .unwrap_quote_event();
    assert_eq!(kline_ev.into_payload().unwrap_kline()[0].trades(), 55);

    let funding_snap = r#"{"type":"quote-event","channel":"fundingRate.30000001","content":{"channel":"fundingRate.30000001","data":[{"avgPremiumIndex":"-0.00015549","contractId":"30000001","fundingIndex":"45377.800026138814166071","fundingRate":"0.00005000","fundingRateIntervalMin":"240","fundingTime":"1797292800000","fundingTimestamp":"1797304380000","impactAskPrice":"45364.3","impactBidPrice":"45363.6","impactMarginNotional":"100","indexPrice":"45393.1965211532","interestRate":"0.0003","markPrice":"45377.800026138814166071","oraclePrice":"45377.800026138814166071","predictedFundingRate":"0.00005000","premiumIndex":"-0.00015914","premiumIndexTimestamp":"1797304380000","previousFundingRate":"0.00005000","previousFundingTimestamp":"1797292740000","settlement":false}],"dataType":"Snapshot"}}"#;
    let funding_ev = serde_json::from_str::<WsPublicMessage>(funding_snap)
      .unwrap()
      .unwrap_quote_event();
    let funding_rows = funding_ev.into_payload().unwrap_funding_rate();
    assert!(!funding_rows[0].is_settlement());
    assert!(funding_rows[0].forecast_funding_rate().is_none());

    let generic_content: QuoteEventContent<FundingRate> =
      serde_json::from_str(r#"{"channel":"fundingRate.30000001","dataType":"Snapshot","data":[]}"#)
        .unwrap();
    assert!(generic_content.into_data().is_empty());

    let ping: WsPublicMessage =
      serde_json::from_str(r#"{"type":"ping","time":"1773833240000"}"#).unwrap();
    assert_eq!(
      ping.unwrap_ping().time(),
      TimestampMs::new(1_773_833_240_000)
    );

    let err_msg: WsPublicMessage = serde_json::from_str(
      r#"{"type":"error","code":"INVALID_PARAMETER","msg":"unknown channel","channel":"bogus"}"#,
    )
    .unwrap();
    let ws_err = err_msg.unwrap_error();
    assert_eq!(ws_err.code(), Some(&ResponseCode::InvalidParameter));
    assert_eq!(ws_err.channel(), Some("bogus"));
  }

  #[test]
  fn private_ws_fixtures() {
    let conn: WsPrivateMessage = serde_json::from_str(
      r#"{"sid":"371619ee-b099-751a-74b1-b46e98606322","type":"connected","time":"1773832863182"}"#,
    )
    .unwrap();
    let conn = conn.unwrap_connected();
    assert_eq!(conn.time(), Some(TimestampMs::new(1_773_832_863_182)));

    let snap_raw = r#"{
      "type":"trade-event",
      "content":{
        "event":"Snapshot",
        "version":907,
        "time":1773832863190,
        "accountId":0,
        "data":{
          "account":[{"id":"729074578726322703","userId":"600162890833461506","clientAccountId":"main","status":"NORMAL","createdTime":"1773826958034","updatedTime":"1773832101293"}],
          "collateral":[{"coinId":"1000","amount":"83.512690","cumDepositAmount":"160.000000","cumWithdrawAmount":"0","cumTransferInAmount":"0","cumTransferOutAmount":"0","updatedTime":"1773832800161"}],
          "position":[{"contractId":"10000002","openSize":"0.03","openValue":"69.600200","fundingFee":"-0.000289","updatedTime":"1773832690744"}],
          "order":[{"id":"729107150223180559","contractId":"10000002","side":"SELL","type":"STOP_MARKET","status":"UNTRIGGERED","updatedTime":"1773832690765"}]
        }
      }
    }"#;
    let snap = serde_json::from_str::<WsPrivateMessage>(snap_raw)
      .unwrap()
      .unwrap_trade_event();
    assert_eq!(snap.event(), &WsTradeEventKind::Snapshot);
    assert_eq!(snap.version(), 907);
    assert_eq!(snap.time(), TimestampMs::new(1_773_832_863_190));
    assert_eq!(snap.account_id(), AccountId::new(0));
    assert_eq!(
      snap.data().account()[0].id(),
      AccountId::new(729_074_578_726_322_703)
    );
    assert_eq!(snap.data().order()[0].status(), &OrderStatus::Untriggered);

    let reencoded = serde_json::to_string(&WsPrivateMessage::TradeEvent(snap)).unwrap();
    assert!(reencoded.contains(r#""version":907"#));
    assert!(reencoded.contains(r#""time":1773832863190"#));
    assert!(reencoded.contains(r#""accountId":0"#));

    let order_upd = r#"{
      "type":"trade-event",
      "content":{
        "event":"ORDER_UPDATE",
        "version":916,
        "time":1773833120269,
        "accountId":0,
        "data":{
          "order":[{"id":"729107150223180559","contractId":"10000002","side":"SELL","type":"STOP_MARKET","status":"FILLED","triggerPrice":"2310.00","cumMatchSize":"0.02","cumMatchValue":"46.1952","cumMatchFee":"0.017554","updatedTime":"1773833120256"}],
          "orderFillTransaction":[{"id":"729108951626416911","orderId":"729107150223180559","fillSize":"0.02","fillValue":"46.1952","fillFee":"0.017554","fillPrice":"2309.76","direction":"TAKER","matchTime":"1773833120252"}],
          "position":[{"contractId":"10000002","openSize":"0.01","openValue":"23.200067","fundingFee":"-0.000096","updatedTime":"1773833120269"}],
          "collateral":[{"coinId":"1000","amount":"129.690336","cumPositionSellAmount":"46.1952","cumFillFeeAmount":"-0.046603","updatedTime":"1773833120269"}]
        }
      }
    }"#;
    let upd = serde_json::from_str::<WsPrivateMessage>(order_upd)
      .unwrap()
      .unwrap_trade_event();
    assert_eq!(upd.event(), &WsTradeEventKind::OrderUpdate);
    assert_eq!(upd.data().order_fill_transaction().len(), 1);

    let xfer_upd = r#"{
      "type":"trade-event",
      "content":{
        "event":"TRANSFER_OUT_UPDATE",
        "version":920,
        "time":1773833140579,
        "accountId":0,
        "data":{
          "transferOut":[{"id":"729109036640764687","accountId":"729074578726322703","coinId":"1000","amount":"1.000000","receiverAccountId":"729108352151323326","clientTransferId":"870080323493747","transferReason":"USER_TRANSFER","status":"SUCCESS_CENSOR_SUCCESS","receiverTransferInId":"729109036745622206","collateralTransactionId":"729109036863062799","createdTime":"1773833140526","updatedTime":"1773833140579"}],
          "collateral":[{"coinId":"1000","amount":"128.690336","cumTransferOutAmount":"-1.000000","updatedTime":"1773833140579"}],
          "collateralTransaction":[{"id":"729109036863062799","type":"TRANSFER_OUT","deltaAmount":"-1.000000","beforeAmount":"129.690336","transferOutId":"729109036640764687","censorStatus":"CENSOR_SUCCESS","createdTime":"1773833140575","updatedTime":"1773833140579"}]
        }
      }
    }"#;
    let tx_ev = serde_json::from_str::<WsPrivateMessage>(xfer_upd)
      .unwrap()
      .unwrap_trade_event();
    assert_eq!(tx_ev.event(), &WsTradeEventKind::TransferOutUpdate);
    assert_eq!(tx_ev.data().transfer_out().len(), 1);
    assert_eq!(tx_ev.data().collateral_transaction().len(), 1);
  }

  #[test]
  fn ws_out_of_order_keys_and_from_value() {
    // Public quote-event with `content` BEFORE `type` AND inner `data` BEFORE `channel`.
    let out_of_order_public = r#"{
      "content":{
        "data":[{"contractId":"30000001","contractName":"BTCUSDC","isBestMatch":true,"isBuyerMaker":false,"makerOrderId":"1","price":"45000.0","size":"0.1","takerOrderId":"2","ticketId":"t-1","time":"1797304433180","value":"4500.0"}],
        "dataType":"changed",
        "channel":"trades.30000001"
      },
      "channel":"trades.30000001",
      "type":"quote-event"
    }"#;
    let parsed_pub: WsPublicMessage = serde_json::from_str(out_of_order_public).unwrap();
    let val = serde_json::to_value(&parsed_pub).unwrap();
    let roundtrip_pub: WsPublicMessage = serde_json::from_value(val).unwrap();
    assert_eq!(roundtrip_pub, parsed_pub);

    // Every WsPublicMessage variant through serde_json::to_value -> from_value (alphabetical keys).
    let pub_samples = [
      WsPublicMessage::Connected(WsConnected::new(SessionId::from_static("sid-1"))),
      WsPublicMessage::Subscribed(WsSubscribed::new("ticker.30000001")),
      WsPublicMessage::Unsubscribed(WsUnsubscribed::new("ticker.30000001")),
      WsPublicMessage::QuoteEvent(TypedQuoteEvent::new(
        "metadata",
        WsDataType::Snapshot,
        QuoteEventPayload::Metadata(ThinVec::empty()),
      )),
      WsPublicMessage::Ping(WsPing::new(TimestampMs::new(1000))),
      WsPublicMessage::Pong(WsPong::new(TimestampMs::new(1000))),
      WsPublicMessage::Error(std::boxed::Box::new(
        WsError::new()
          .with_code(ResponseCode::RateLimitExceeded)
          .with_content(Utf8Bytes::from_static("slow down")),
      )),
    ];
    for msg in pub_samples {
      let v = serde_json::to_value(&msg).unwrap();
      let decoded: WsPublicMessage = serde_json::from_value(v).unwrap();
      assert_eq!(decoded, msg);
    }

    // Private trade-event with `content` BEFORE `type` AND via serde_json::from_value.
    let out_of_order_priv = r#"{
      "content":{"data":{},"accountId":0,"time":1773832863190,"version":1,"event":"Snapshot"},
      "type":"trade-event"
    }"#;
    let parsed_priv: WsPrivateMessage = serde_json::from_str(out_of_order_priv).unwrap();
    let v = serde_json::to_value(&parsed_priv).unwrap();
    assert_eq!(
      serde_json::from_value::<WsPrivateMessage>(v).unwrap(),
      parsed_priv
    );

    let priv_err_ooo = r#"{"content":"auth failed","code":"SIGNATURE_ERROR","type":"error"}"#;
    let parsed_err: WsPrivateMessage = serde_json::from_str(priv_err_ooo).unwrap();
    let v_err = serde_json::to_value(&parsed_err).unwrap();
    assert_eq!(
      serde_json::from_value::<WsPrivateMessage>(v_err).unwrap(),
      parsed_err
    );

    // Outbound client frames with reversed keys and from_value.
    let sub_ooo: WsSubscribeRequest =
      serde_json::from_str(r#"{"channel":"ticker.all.1s","type":"subscribe"}"#).unwrap();
    assert_eq!(sub_ooo.channel(), "ticker.all.1s");
    assert_eq!(
      serde_json::from_value::<WsSubscribeRequest>(serde_json::to_value(&sub_ooo).unwrap())
        .unwrap(),
      sub_ooo
    );
    let pong_ooo: WsPong =
      serde_json::from_str(r#"{"time":"1773833240000","type":"pong"}"#).unwrap();
    assert_eq!(
      serde_json::from_value::<WsPong>(serde_json::to_value(&pong_ooo).unwrap()).unwrap(),
      pong_ooo
    );
    let client_ooo: WsClientMessage =
      serde_json::from_str(r#"{"channel":"depth.30000001.15","type":"unsubscribe"}"#).unwrap();
    assert!(client_ooo.is_unsubscribe());
    assert_eq!(
      serde_json::from_value::<WsClientMessage>(serde_json::to_value(&client_ooo).unwrap())
        .unwrap(),
      client_ooo
    );

    // Duplicate keys must fail even on the buffered path.
    assert!(
      serde_json::from_str::<WsPublicMessage>(
        r#"{"content":{"channel":"metadata","dataType":"Snapshot","data":[],"data":[]},"type":"quote-event"}"#
      )
      .is_err()
    );
    assert!(
      serde_json::from_str::<WsPrivateMessage>(
        r#"{"content":{"event":"Snapshot","version":1,"version":2,"time":1000,"accountId":0,"data":{}},"type":"trade-event"}"#
      )
      .is_err()
    );
  }

  #[cfg(feature = "strict-serde")]
  #[test]
  fn strict_serde_rejects_unknown_fields_and_variants() {
    assert!(serde_json::from_str::<ServerTime>(r#"{"timeMillis":"1","extra":true}"#).is_err());
    assert!(serde_json::from_str::<OrderStatus>(r#""FUTURE_STATUS""#).is_err());
    assert!(serde_json::from_str::<ResponseCode>(r#""UNKNOWN_CODE""#).is_err());
    assert!(serde_json::from_str::<WsTradeEventKind>(r#""FUTURE_EVENT""#).is_err());

    // Unexpected cross-variant fields on WS frames.
    assert!(
      serde_json::from_str::<WsPublicMessage>(
        r#"{"type":"subscribed","channel":"ticker.30000001","time":"123"}"#
      )
      .is_err()
    );
    assert!(
      serde_json::from_str::<WsPublicMessage>(
        r#"{"content":"bad","sid":"s-1","type":"connected"}"#
      )
      .is_err()
    );
    assert!(
      serde_json::from_str::<WsClientMessage>(
        r#"{"type":"subscribe","channel":"metadata","time":"123"}"#
      )
      .is_err()
    );

    // Unknown field inside buffered `content` when `content` precedes `type`.
    assert!(
      serde_json::from_str::<WsPublicMessage>(
        r#"{"content":{"channel":"metadata","dataType":"Snapshot","data":[],"unknown":1},"type":"quote-event"}"#
      )
      .is_err()
    );
    assert!(
      serde_json::from_str::<WsPrivateMessage>(
        r#"{"content":{"event":"Snapshot","version":1,"time":1000,"accountId":0,"data":{},"unknown":1},"type":"trade-event"}"#
      )
      .is_err()
    );
  }

  #[cfg(not(feature = "strict-serde"))]
  #[test]
  fn lenient_serde_preserves_forward_compatibility() {
    let st: ServerTime = serde_json::from_str(r#"{"timeMillis":"123","futureField":42}"#).unwrap();
    assert_eq!(st.time_millis(), TimestampMs::new(123));

    let status: OrderStatus = serde_json::from_str(r#""FUTURE_STATUS""#).unwrap();
    assert!(status.is_other());
    assert_eq!(
      serde_json::to_string(&status).unwrap(),
      r#""FUTURE_STATUS""#
    );

    let ws_pub: WsPublicMessage = serde_json::from_str(
      r#"{"content":{"channel":"metadata","dataType":"Snapshot","data":[],"future":true},"futureOuter":1,"type":"quote-event"}"#,
    )
    .unwrap();
    assert!(ws_pub.is_quote_event());
  }
}
