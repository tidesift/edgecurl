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

#[test]
fn core_decimal_hex_ids_timestamps_and_closed_enums_complete() {
  // Decimal parts, Display, FromStr, TryFrom<&str>, From<ints>, Neg/Add/Sub.
  let neg_parts = Decimal::from_parts(12_345, 0, 0, true, 2);
  assert_eq!(neg_parts, Decimal::from_str_exact("-123.45").unwrap());
  assert_eq!(std::format!("{neg_parts}"), "-123.45");
  assert_eq!(
    "42.5".parse::<Decimal>().unwrap(),
    Decimal::try_from("42.5").unwrap()
  );
  assert_eq!(Decimal::from(1_u8), Decimal::ONE);
  assert_eq!(Decimal::from(2_u16), Decimal::from(2_u64));
  assert_eq!(Decimal::from(-1_i8), -Decimal::ONE);
  assert_eq!(Decimal::from(-2_i16), Decimal::from(-2_i64));
  assert_eq!(Decimal::ONE + Decimal::TEN, Decimal::from(11_u32));
  assert_eq!(Decimal::TEN - Decimal::ONE, Decimal::from(9_u32));

  // HexU64 & HexU128 From/Display conversions.
  let h64 = HexU64::from(42_u64);
  assert_eq!(u64::from(h64), 42_u64);
  let h128 = HexU128::from(0xdead_u128);
  assert_eq!(u128::from(h128), 0xdead_u128);
  assert_eq!(std::format!("{h128}"), "0xdead");

  // u64 ID newtype & TimestampMs/TimestampSec conversions, Display, FromStr.
  let cid = ContractId::from(30_000_001_u64);
  assert_eq!(u64::from(cid), 30_000_001);
  assert_eq!(std::format!("{cid}"), "30000001");
  assert!("bad".parse::<ContractId>().is_err());

  let ms = TimestampMs::from(123_456_i64);
  assert_eq!(i64::from(ms), 123_456);
  assert_eq!(std::format!("{ms}"), "123456");
  assert_eq!("123456".parse::<TimestampMs>().unwrap(), ms);
  assert!("bad".parse::<TimestampMs>().is_err());

  let sec = TimestampSec::from(789_i64);
  assert_eq!(sec.as_secs(), 789);
  assert_eq!(i64::from(sec), 789);
  assert_eq!(std::format!("{sec}"), "789");
  assert_eq!("789".parse::<TimestampSec>().unwrap(), sec);
  assert!("bad".parse::<TimestampSec>().is_err());

  // Closed enum impls: OrderSide, MarginMode, KlinePriceType, KlineInterval, DepthLevel, DepthType, FillDirection, WsDataType.
  assert_eq!(OrderSide::Sell.opposite(), OrderSide::Buy);
  assert_eq!("SELL".parse::<OrderSide>().unwrap(), OrderSide::Sell);
  assert_eq!(<OrderSide as AsRef<str>>::as_ref(&OrderSide::Buy), "BUY");
  assert!(<OrderSide as PartialEq<str>>::eq(&OrderSide::Buy, "BUY"));
  assert!(<OrderSide as PartialEq<&str>>::eq(&OrderSide::Buy, &"BUY"));
  assert!(<str as PartialEq<OrderSide>>::eq("BUY", &OrderSide::Buy));
  assert!(<&str as PartialEq<OrderSide>>::eq(&"BUY", &OrderSide::Buy));

  assert_eq!(u8::from(MarginMode::Cross), 0);
  assert_eq!(u8::from(MarginMode::Isolated), 1);
  assert_eq!("0".parse::<MarginMode>().unwrap(), MarginMode::Cross);
  assert_eq!("cross".parse::<MarginMode>().unwrap(), MarginMode::Cross);
  assert_eq!(
    "isolated".parse::<MarginMode>().unwrap(),
    MarginMode::Isolated
  );
  assert_eq!(
    "bogus".parse::<MarginMode>(),
    Err(ParseEnumError::new("MarginMode"))
  );

  for (raw, expected) in [
    ("UNKNOWN_PRICE_TYPE", KlinePriceType::Unknown),
    ("LAST_PRICE", KlinePriceType::LastPrice),
    ("ORACLE_PRICE", KlinePriceType::OraclePrice),
    ("INDEX_PRICE", KlinePriceType::IndexPrice),
    ("MARK_PRICE", KlinePriceType::MarkPrice),
    ("ASK1_PRICE", KlinePriceType::Ask1Price),
    ("BID1_PRICE", KlinePriceType::Bid1Price),
    ("OPEN_INTEREST", KlinePriceType::OpenInterest),
  ] {
    assert_eq!(raw.parse::<KlinePriceType>().unwrap(), expected);
    assert_eq!(expected.as_str(), raw);
  }
  assert_eq!(
    "BOGUS".parse::<KlinePriceType>(),
    Err(ParseEnumError::new("KlinePriceType"))
  );

  for (raw, expected, secs) in [
    ("MINUTE_1", KlineInterval::Minute1, 60),
    ("MINUTE_5", KlineInterval::Minute5, 5 * 60),
    ("MINUTE_15", KlineInterval::Minute15, 15 * 60),
    ("MINUTE_30", KlineInterval::Minute30, 30 * 60),
    ("HOUR_1", KlineInterval::Hour1, 3_600),
    ("HOUR_2", KlineInterval::Hour2, 2 * 3_600),
    ("HOUR_4", KlineInterval::Hour4, 4 * 3_600),
    ("HOUR_6", KlineInterval::Hour6, 6 * 3_600),
    ("HOUR_8", KlineInterval::Hour8, 8 * 3_600),
    ("HOUR_12", KlineInterval::Hour12, 12 * 3_600),
    ("DAY_1", KlineInterval::Day1, 86_400),
    ("WEEK_1", KlineInterval::Week1, 7 * 86_400),
    ("MONTH_1", KlineInterval::Month1, 30 * 86_400),
  ] {
    assert_eq!(raw.parse::<KlineInterval>().unwrap(), expected);
    assert_eq!(expected.as_duration().as_secs(), secs);
  }
  assert_eq!(
    "BOGUS".parse::<KlineInterval>(),
    Err(ParseEnumError::new("KlineInterval"))
  );

  assert_eq!("15".parse::<DepthLevel>().unwrap(), DepthLevel::L15);
  assert_eq!("200".parse::<DepthLevel>().unwrap(), DepthLevel::L200);
  assert_eq!(
    "99".parse::<DepthLevel>(),
    Err(ParseEnumError::new("DepthLevel"))
  );

  for (raw, expected) in [
    ("UNKNOWN_DEPTH_TYPE", DepthType::Unknown),
    ("SNAPSHOT", DepthType::Snapshot),
    ("CHANGED", DepthType::Changed),
  ] {
    assert_eq!(raw.parse::<DepthType>().unwrap(), expected);
  }
  assert_eq!(
    "BOGUS".parse::<DepthType>(),
    Err(ParseEnumError::new("DepthType"))
  );

  assert_eq!(
    "MAKER".parse::<FillDirection>().unwrap(),
    FillDirection::Maker
  );
  assert_eq!(
    "TAKER".parse::<FillDirection>().unwrap(),
    FillDirection::Taker
  );
  assert_eq!(
    "BOGUS".parse::<FillDirection>(),
    Err(ParseEnumError::new("FillDirection"))
  );

  assert_eq!(
    "snapshot".parse::<WsDataType>().unwrap(),
    WsDataType::Snapshot
  );
  assert_eq!(
    "BOGUS".parse::<WsDataType>(),
    Err(ParseEnumError::new("WsDataType"))
  );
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

  #[test]
  fn core_serde_error_and_integer_visitor_paths() {
    use serde::{
      Deserialize as _,
      de::value::{I64Deserializer, I128Deserializer, U128Deserializer},
    };

    struct NoneDe;

    impl<'de> serde::Deserializer<'de> for NoneDe {
      type Error = serde_json::Error;

      fn deserialize_any<V: serde::de::Visitor<'de>>(
        self,
        visitor: V,
      ) -> Result<V::Value, Self::Error> {
        visitor.visit_none()
      }

      serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf option unit unit_struct newtype_struct seq tuple tuple_struct
        map struct enum identifier ignored_any
      }
    }

    assert_eq!(Empty::deserialize(NoneDe).unwrap(), Empty);
    assert!(serde_json::from_str::<Empty>("123").is_err());

    // HexU64 visitor error & signed-int paths.
    assert!(serde_json::from_str::<HexU64>("true").is_err());
    assert!(serde_json::from_str::<HexU64>("-1").is_err());
    assert_eq!(
      HexU64::deserialize(I64Deserializer::<serde_json::Error>::new(42)).unwrap(),
      HexU64::new(42)
    );
    assert!(serde_json::from_str::<HexU64>(r#""0xzz""#).is_err());

    // HexU128 visitor u64, i64, u128, i128, str, and error paths.
    assert!(serde_json::from_str::<HexU128>("true").is_err());
    assert_eq!(
      serde_json::from_str::<HexU128>("42").unwrap(),
      HexU128::new(42)
    );
    assert!(serde_json::from_str::<HexU128>("-1").is_err());
    assert_eq!(
      HexU128::deserialize(I64Deserializer::<serde_json::Error>::new(42)).unwrap(),
      HexU128::new(42)
    );
    assert_eq!(
      HexU128::deserialize(U128Deserializer::<serde_json::Error>::new(u128::MAX)).unwrap(),
      HexU128::new(u128::MAX)
    );
    assert_eq!(
      HexU128::deserialize(I128Deserializer::<serde_json::Error>::new(99)).unwrap(),
      HexU128::new(99)
    );
    assert!(HexU128::deserialize(I128Deserializer::<serde_json::Error>::new(-1)).is_err());
    assert!(serde_json::from_str::<HexU128>(r#""0xzz""#).is_err());

    // string_u64_id_newtype! visitor error & signed-int paths.
    assert!(serde_json::from_str::<ContractId>("true").is_err());
    assert!(serde_json::from_str::<ContractId>("-1").is_err());
    assert_eq!(
      ContractId::deserialize(I64Deserializer::<serde_json::Error>::new(7)).unwrap(),
      ContractId::new(7)
    );
    assert!(serde_json::from_str::<ContractId>(r#""bad""#).is_err());

    // TimestampMs & TimestampSec visitor paths.
    assert!(serde_json::from_str::<TimestampMs>("true").is_err());
    assert_eq!(
      serde_json::from_str::<TimestampMs>("-500").unwrap(),
      TimestampMs::new(-500)
    );
    assert!(serde_json::from_str::<TimestampMs>("18446744073709551615").is_err());
    assert!(serde_json::from_str::<TimestampMs>(r#""bad""#).is_err());

    assert!(serde_json::from_str::<TimestampSec>("true").is_err());
    assert_eq!(
      serde_json::from_str::<TimestampSec>("-10").unwrap(),
      TimestampSec::new(-10)
    );
    assert!(serde_json::from_str::<TimestampSec>("18446744073709551615").is_err());
    assert!(serde_json::from_str::<TimestampSec>(r#""bad""#).is_err());

    // MarginMode & DepthLevel visitor paths.
    assert!(serde_json::from_str::<MarginMode>("true").is_err());
    assert_eq!(
      serde_json::from_str::<MarginMode>("0").unwrap(),
      MarginMode::Cross
    );
    assert!(serde_json::from_str::<MarginMode>("2").is_err());
    assert_eq!(
      MarginMode::deserialize(I64Deserializer::<serde_json::Error>::new(0)).unwrap(),
      MarginMode::Cross
    );
    assert_eq!(
      MarginMode::deserialize(I64Deserializer::<serde_json::Error>::new(1)).unwrap(),
      MarginMode::Isolated
    );
    assert!(MarginMode::deserialize(I64Deserializer::<serde_json::Error>::new(-1)).is_err());
    assert!(serde_json::from_str::<MarginMode>(r#""bad""#).is_err());

    assert!(serde_json::from_str::<DepthLevel>("true").is_err());
    assert_eq!(
      serde_json::from_str::<DepthLevel>("200").unwrap(),
      DepthLevel::L200
    );
    assert!(serde_json::from_str::<DepthLevel>("99").is_err());
    assert_eq!(
      DepthLevel::deserialize(I64Deserializer::<serde_json::Error>::new(15)).unwrap(),
      DepthLevel::L15
    );
    assert_eq!(
      DepthLevel::deserialize(I64Deserializer::<serde_json::Error>::new(200)).unwrap(),
      DepthLevel::L200
    );
    assert!(DepthLevel::deserialize(I64Deserializer::<serde_json::Error>::new(-1)).is_err());
    assert_eq!(
      serde_json::from_str::<DepthLevel>(r#""15""#).unwrap(),
      DepthLevel::L15
    );
    assert!(serde_json::from_str::<DepthLevel>(r#""bad""#).is_err());
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
mod alloc_tests {
  use std::{format, string::String};

  use crate::{
    AccountStatus, ApiError, ApiResponse, CensorStatus, ClientOrderId, ClientTransferId, CoinName,
    CollateralTransactionType, ContractId, ContractName, Decimal, DepthLevel, EnvelopeError,
    EvmAddress, HexData, InvalidEvmAddressError, InvalidHexDataError, KlineInterval,
    KlinePriceType, LiquidityLevel, OrderStatus, OrderType, PageData, PageOffset,
    PositionTransactionType, ResponseCode, SessionId, ThinVec, TicketId, TimeInForce, TimestampMs,
    TransferReason, TransferStatus, Utf8Bytes, WsTradeEventKind,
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

  #[test]
  fn alloc_enums_string_ids_errors_and_ws_helpers_complete() {
    use core::borrow::Borrow;
    use std::boxed::Box;

    use crate::{
      OrderSide, WsDataType,
      ws::{
        QuoteEventPayload, TypedQuoteEvent, WsConnected, WsError, WsPrivateMessage,
        WsPublicMessage, WsSubscribed, WsUnsubscribed,
      },
    };

    // Alloc-gated TryFrom<String> for Decimal & closed enums.
    assert_eq!(
      Decimal::try_from(String::from("12.34")).unwrap(),
      Decimal::from_str_exact("12.34").unwrap()
    );
    assert_eq!(
      OrderSide::try_from(String::from("SELL")).unwrap(),
      OrderSide::Sell
    );

    // string_id_newtype! complete trait surface.
    let cid = ClientOrderId::from(Utf8Bytes::from_static("ord-42"));
    let derefed: &str = &cid;
    assert_eq!(derefed, "ord-42");
    assert_eq!(<ClientOrderId as AsRef<str>>::as_ref(&cid), "ord-42");
    assert_eq!(<ClientOrderId as Borrow<str>>::borrow(&cid), "ord-42");
    assert_eq!(format!("{cid}"), "ord-42");
    assert_eq!("ord-42".parse::<ClientOrderId>().unwrap(), cid);
    assert!(<ClientOrderId as PartialEq<str>>::eq(&cid, "ord-42"));
    assert!(<ClientOrderId as PartialEq<&str>>::eq(&cid, &"ord-42"));
    assert!(<str as PartialEq<ClientOrderId>>::eq("ord-42", &cid));
    assert!(<&str as PartialEq<ClientOrderId>>::eq(&"ord-42", &cid));
    assert_eq!(Utf8Bytes::from(cid.clone()).as_str(), "ord-42");
    assert_eq!(cid.into_inner().as_str(), "ord-42");

    // open_str_enum_impls! trait surface + EVERY variant of all 11 open enums.
    let rc = ResponseCode::from(Utf8Bytes::from_static("SUCCESS"));
    assert_eq!(rc, ResponseCode::Success);
    assert_eq!(<ResponseCode as AsRef<str>>::as_ref(&rc), "SUCCESS");
    assert_eq!("SUCCESS".parse::<ResponseCode>().unwrap(), rc);
    assert!(<ResponseCode as PartialEq<str>>::eq(&rc, "SUCCESS"));
    assert!(<ResponseCode as PartialEq<&str>>::eq(&rc, &"SUCCESS"));
    assert!(<str as PartialEq<ResponseCode>>::eq("SUCCESS", &rc));
    assert!(<&str as PartialEq<ResponseCode>>::eq(&"SUCCESS", &rc));
    assert_eq!(
      ResponseCode::from(String::from("SUCCESS")),
      ResponseCode::Success
    );
    assert_eq!(
      ResponseCode::from(String::from("CUSTOM_ERR")).as_str(),
      "CUSTOM_ERR"
    );

    for v in [
      ResponseCode::Success,
      ResponseCode::InvalidParameter,
      ResponseCode::GatewayParamInvalid,
      ResponseCode::GatewayHeaderRequired,
      ResponseCode::AccountNotFound,
      ResponseCode::InsufficientBalance,
      ResponseCode::OrderNotFound,
      ResponseCode::SignatureError,
      ResponseCode::RateLimitExceeded,
      ResponseCode::Other(Utf8Bytes::from_static("X_CODE")),
    ] {
      assert_eq!(ResponseCode::from(v.as_str()), v);
    }

    for v in [
      LiquidityLevel::High,
      LiquidityLevel::Medium,
      LiquidityLevel::Low,
      LiquidityLevel::Other(Utf8Bytes::from_static("X_LIQ")),
    ] {
      assert_eq!(LiquidityLevel::from(v.as_str()), v);
    }

    for v in [
      OrderType::Unknown,
      OrderType::Limit,
      OrderType::Market,
      OrderType::StopLimit,
      OrderType::StopMarket,
      OrderType::TakeProfitLimit,
      OrderType::TakeProfitMarket,
      OrderType::Other(Utf8Bytes::from_static("X_OT")),
    ] {
      assert_eq!(OrderType::from(v.as_str()), v);
    }

    for v in [
      TimeInForce::Unknown,
      TimeInForce::GoodTilCancel,
      TimeInForce::ImmediateOrCancel,
      TimeInForce::FillOrKill,
      TimeInForce::PostOnly,
      TimeInForce::Other(Utf8Bytes::from_static("X_TIF")),
    ] {
      assert_eq!(TimeInForce::from(v.as_str()), v);
    }

    for v in [
      OrderStatus::Unknown,
      OrderStatus::Pending,
      OrderStatus::Open,
      OrderStatus::Filled,
      OrderStatus::Canceling,
      OrderStatus::Canceled,
      OrderStatus::Untriggered,
      OrderStatus::Other(Utf8Bytes::from_static("X_OS")),
    ] {
      assert_eq!(OrderStatus::from(v.as_str()), v);
    }

    for v in [
      AccountStatus::Unknown,
      AccountStatus::Censoring,
      AccountStatus::Normal,
      AccountStatus::Disabled,
      AccountStatus::Invalid,
      AccountStatus::Other(Utf8Bytes::from_static("X_AS")),
    ] {
      assert_eq!(AccountStatus::from(v.as_str()), v);
    }

    for v in [
      CollateralTransactionType::Unknown,
      CollateralTransactionType::Deposit,
      CollateralTransactionType::Withdraw,
      CollateralTransactionType::TransferIn,
      CollateralTransactionType::TransferOut,
      CollateralTransactionType::PositionBuy,
      CollateralTransactionType::PositionSell,
      CollateralTransactionType::PositionFunding,
      CollateralTransactionType::FillFeeIncome,
      CollateralTransactionType::BugFix,
      CollateralTransactionType::Other(Utf8Bytes::from_static("X_CT")),
    ] {
      assert_eq!(CollateralTransactionType::from(v.as_str()), v);
    }

    for v in [
      PositionTransactionType::Unknown,
      PositionTransactionType::BuyPosition,
      PositionTransactionType::SellPosition,
      PositionTransactionType::FundingSettlement,
      PositionTransactionType::Liquidate,
      PositionTransactionType::Deleverage,
      PositionTransactionType::Other(Utf8Bytes::from_static("X_PT")),
    ] {
      assert_eq!(PositionTransactionType::from(v.as_str()), v);
    }

    for v in [
      CensorStatus::Unknown,
      CensorStatus::Init,
      CensorStatus::CensorSuccess,
      CensorStatus::CensorFailure,
      CensorStatus::L2Approved,
      CensorStatus::L2Reject,
      CensorStatus::L2RejectApproved,
      CensorStatus::Other(Utf8Bytes::from_static("X_CS")),
    ] {
      assert_eq!(CensorStatus::from(v.as_str()), v);
    }

    for v in [
      TransferReason::Unknown,
      TransferReason::UserTransfer,
      TransferReason::FastWithdraw,
      TransferReason::CrossDeposit,
      TransferReason::CrossWithdraw,
      TransferReason::Other(Utf8Bytes::from_static("X_TR")),
    ] {
      assert_eq!(TransferReason::from(v.as_str()), v);
    }

    for v in [
      TransferStatus::Unknown,
      TransferStatus::PendingChecking,
      TransferStatus::PendingCensoring,
      TransferStatus::SuccessCensorSuccess,
      TransferStatus::SuccessL2Approved,
      TransferStatus::FailedCheckInvalid,
      TransferStatus::FailedCensorFailure,
      TransferStatus::FailedL2Reject,
      TransferStatus::FailedL2RejectApproved,
      TransferStatus::Other(Utf8Bytes::from_static("X_TS")),
    ] {
      assert_eq!(TransferStatus::from(v.as_str()), v);
    }

    for v in [
      WsTradeEventKind::Snapshot,
      WsTradeEventKind::OrderUpdate,
      WsTradeEventKind::DepositUpdate,
      WsTradeEventKind::WithdrawUpdate,
      WsTradeEventKind::TransferInUpdate,
      WsTradeEventKind::TransferOutUpdate,
      WsTradeEventKind::FundingSettlement,
      WsTradeEventKind::Other(Utf8Bytes::from_static("X_TE")),
    ] {
      assert_eq!(WsTradeEventKind::from(v.as_str()), v);
    }

    // ApiError Display (with trace_id and empty fields), ApiResponse::into_optional_data, PageData::into_items.
    let api_full = ApiError::new(ResponseCode::OrderNotFound)
      .with_msg(Utf8Bytes::from_static("gone"))
      .with_trace_id(Utf8Bytes::from_static("tr-7"));
    let api_full_str = format!("{api_full}");
    assert!(api_full_str.contains("ORDER_NOT_FOUND"));
    assert!(api_full_str.contains("gone"));
    assert!(api_full_str.contains("traceId=tr-7"));
    let api_empty = ApiError::new(ResponseCode::AccountNotFound)
      .with_msg(Utf8Bytes::new())
      .with_trace_id(Utf8Bytes::new());
    assert_eq!(format!("{api_empty}"), "edgeX API error ACCOUNT_NOT_FOUND");

    assert_eq!(ApiResponse::ok(9_u32).into_optional_data(), Ok(Some(9_u32)));
    assert_eq!(
      ApiResponse::<u32>::err(ResponseCode::Success, None).into_optional_data(),
      Ok(None)
    );
    assert!(
      ApiResponse::<u32>::err(ResponseCode::SignatureError, None)
        .into_optional_data()
        .is_err()
    );

    let page = PageData::new(ThinVec::<u32>::empty(), None);
    assert!(page.into_items().is_empty());

    // WsError Display across msg, content fallback, channel, and empty cases.
    let ws_err_msg = WsError::new()
      .with_code(ResponseCode::InvalidParameter)
      .with_msg(Utf8Bytes::from_static("bad"))
      .with_channel(Utf8Bytes::from_static("ticker.1"));
    let ws_err_msg_s = format!("{ws_err_msg}");
    assert!(ws_err_msg_s.contains("[INVALID_PARAMETER]"));
    assert!(ws_err_msg_s.contains(": bad"));
    assert!(ws_err_msg_s.contains("(channel=ticker.1)"));

    let ws_err_content = WsError::new()
      .with_msg(Utf8Bytes::new())
      .with_content(Utf8Bytes::from_static("detail"));
    assert_eq!(format!("{ws_err_content}"), "edgeX WebSocket error: detail");
    assert_eq!(format!("{}", WsError::new()), "edgeX WebSocket error");

    // WsChannel Display & subscribe/unsubscribe helpers.
    let cid = ContractId::new(30_000_001);
    for (ch, expected) in [
      (WsChannel::Metadata, "metadata"),
      (WsChannel::Ticker(cid), "ticker.30000001"),
      (WsChannel::TickerAll1s, "ticker.all.1s"),
      (
        WsChannel::depth(cid, DepthLevel::L200),
        "depth.30000001.200",
      ),
      (WsChannel::Trades(cid), "trades.30000001"),
      (
        WsChannel::kline(KlinePriceType::MarkPrice, cid, KlineInterval::Hour1),
        "kline.MARK_PRICE.30000001.HOUR_1",
      ),
      (WsChannel::FundingRate(cid), "fundingRate.30000001"),
      (WsChannel::FundingRateAll, "fundingRate.all"),
    ] {
      assert_eq!(format!("{ch}"), expected);
      assert_eq!(ch.channel_name(), expected);
    }
    let unsub_ch = WsChannel::Metadata.to_unsubscribe_request();
    assert!(unsub_ch.is_unsubscribe());
    assert_eq!(
      WsSubscribeRequest::subscribe("metadata").wire_type(),
      "subscribe"
    );

    let ping = WsPing::new(TimestampMs::new(100));
    let pong = WsPong::from_ping(&ping);
    assert_eq!(WsClientMessage::from(unsub_ch).wire_type(), "unsubscribe");
    assert_eq!(
      WsClientMessage::from(WsSubscribeRequest::subscribe("metadata")).wire_type(),
      "subscribe"
    );
    assert_eq!(WsClientMessage::from(ping).wire_type(), "ping");
    assert_eq!(WsClientMessage::from(pong).wire_type(), "pong");

    // QuoteEventPayload prefix, len, is_empty for all 6 variants.
    for (payload, prefix) in [
      (QuoteEventPayload::Metadata(ThinVec::empty()), "metadata"),
      (QuoteEventPayload::Ticker(ThinVec::empty()), "ticker"),
      (QuoteEventPayload::Depth(ThinVec::empty()), "depth"),
      (QuoteEventPayload::Trades(ThinVec::empty()), "trades"),
      (QuoteEventPayload::Kline(ThinVec::empty()), "kline"),
      (
        QuoteEventPayload::FundingRate(ThinVec::empty()),
        "fundingRate",
      ),
    ] {
      assert_eq!(payload.channel_prefix(), prefix);
      assert!(payload.is_empty());
    }

    // WsPublicMessage::wire_type & WsPrivateMessage::wire_type for all variants.
    let conn = WsConnected::new(SessionId::from_static("s1"));
    for (msg, tag) in [
      (WsPublicMessage::Connected(conn.clone()), "connected"),
      (
        WsPublicMessage::Subscribed(WsSubscribed::new("m")),
        "subscribed",
      ),
      (
        WsPublicMessage::Unsubscribed(WsUnsubscribed::new("m")),
        "unsubscribed",
      ),
      (
        WsPublicMessage::QuoteEvent(TypedQuoteEvent::new(
          "metadata",
          WsDataType::Snapshot,
          QuoteEventPayload::Metadata(ThinVec::empty()),
        )),
        "quote-event",
      ),
      (WsPublicMessage::Ping(ping), "ping"),
      (WsPublicMessage::Pong(pong), "pong"),
      (WsPublicMessage::Error(Box::new(WsError::new())), "error"),
    ] {
      assert_eq!(msg.wire_type(), tag);
    }

    for (msg, tag) in [
      (WsPrivateMessage::Connected(conn), "connected"),
      (WsPrivateMessage::Ping(ping), "ping"),
      (WsPrivateMessage::Pong(pong), "pong"),
      (WsPrivateMessage::Error(Box::new(WsError::new())), "error"),
    ] {
      assert_eq!(msg.wire_type(), tag);
    }
  }
}

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
mod serde_wire_tests {
  use crate::{
    AccountId, ApiResponse, ClientOrderId, ClientTransferId, CoinId, ContractId, Decimal,
    DepthLevel, DepthType, Empty, EnvelopeError, EvmAddress, FillDirection, HexData, HexU64,
    HexU128, KlineInterval, KlinePriceType, LiquidityLevel, MarginMode, Nonce, OrderId, OrderSide,
    OrderStatus, OrderType, PageData, ResponseCode, ResponseEnvelope, SessionId, ThinVec,
    TimeInForce, TimestampMs, TimestampSec, TransferReason, TransferStatus, Utf8Bytes, WsDataType,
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
        },
        "contractDisplayAliases":{"40000001":"30000001","40000002":"30000002"}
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
    let aliases = meta.contract_display_aliases().unwrap();
    assert_eq!(
      aliases.get(&ContractId::new(40_000_001)),
      Some(&ContractId::new(30_000_001))
    );
    assert_eq!(
      aliases.get(&ContractId::new(40_000_002)),
      Some(&ContractId::new(30_000_002))
    );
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
    assert!(tickers[0].liquidity().is_none());

    let fx_ticker_snap = r#"{"type":"quote-event","channel":"ticker.all.1s","content":{"channel":"ticker.all.1s","data":[{"bestAskPrice":"0","bestBidPrice":"0","close":"0.006445","contractId":"30000161","contractName":"JPYUSDC","endTime":"1798209900000","fundingRate":"0.00029879","fundingTime":"1798200000000","high":"0.006445","highTime":"1789563141860","indexPrice":"0.006186972840634292","lastPrice":"0.006445","liquidity":"MEDIUM","low":"0.006445","lowTime":"1789563141860","markPrice":"0.006186727104163828","marketOpen":true,"nextFundingTime":"1798214400000","open":"0.006445","openInterest":"0","oraclePrice":"0.006186727104163828","priceChange":"-0.000042","priceChangePercent":"-0.006474","size":"0","startTime":"1798121700000","trades":"0","value":"0"}],"dataType":"Snapshot"}}"#;
    let fx_tickers = serde_json::from_str::<WsPublicMessage>(fx_ticker_snap)
      .unwrap()
      .unwrap_quote_event()
      .into_payload()
      .unwrap_ticker();
    assert_eq!(fx_tickers[0].liquidity(), Some(&LiquidityLevel::Medium));
    assert_eq!(
      serde_json::to_string(&LiquidityLevel::High).unwrap(),
      r#""HIGH""#
    );
    assert_eq!(
      serde_json::from_str::<LiquidityLevel>(r#""LOW""#).unwrap(),
      LiquidityLevel::Low
    );

    let ws_metadata_snap = r#"{"type":"quote-event","channel":"metadata","content":{"channel":"metadata","data":[{"coinList":[{"assetId":"0x2ce625e94458d39dd0bf3b45a843544dd4a14b8169045a3a3d15aa564b936c5","coinId":"1000","coinName":"USDC","iconUrl":"https://static.edgex.exchange/icons/coin/USDC.png","resolution":"0xf4240","showStepSize":"0.0001","stepSize":"0.000001"}],"contractList":[{"baseCoinId":"1001","contractId":"30000001","contractName":"BTCUSDC","defaultLeverage":"10","defaultMakerFeeRate":"0.0004","defaultTakerFeeRate":"0.00045","displayDigitMerge":"0.1,1,5,10","displayHotIcon":true,"displayMaxLeverage":"100","displayMinLeverage":"1","displayNewIcon":false,"enableBoosterCredit":true,"enableDisplay":true,"enableOpenPosition":true,"enableTrade":true,"fundingImpactMarginNotional":"10","fundingInterestRate":"0.0003","fundingMaxRate":"0.002","fundingMinRate":"-0.002","fundingRateIntervalMin":"240","liquidateFeeRate":"0.01","matchServerName":"edgex-match-server","maxOrderBuyPriceRatio":"0.05","maxOrderSize":"100","maxPositionSize":"300","minOrderSellPriceRatio":"0.05","minOrderSize":"0.001","oraclePriceQuorum":"0x1","oraclePriceSignedAssetId":["BTCUSD"],"oraclePriceSigner":["0xb50cbeba205ddb685db2497eaea07f31a18a53ad"],"quoteCoinId":"1000","resolution":"0x2540be400","riskTierList":[{"maintenanceMarginRate":"0.005","maxLeverage":"100","positionValueUpperBound":"1000000","risk":"21474836","tier":1,"upperBound":"4294967296000000000000"}],"stepSize":"0.001","syntheticAssetId":"0x425443322d31300000000000000000","tickSize":"0.1","tpslSpreadProtectionThreshold":"0.05"}],"global":{"appEnv":"mainnet","appName":"edgeX","appOnlySignOn":"https://pro.edgex.exchange","boosterRatio":"1","chainId":"0xd0f","collateralCoin":{"assetId":"0x2ce625e94458d39dd0bf3b45a843544dd4a14b8169045a3a3d15aa564b936c5","coinId":"1000","coinName":"USDC","iconUrl":"https://static.edgex.exchange/icons/coin/USDC.png","resolution":"0xf4240","showStepSize":"0.0001","stepSize":"0.000001"},"contractAddress":"0xeeb3fb05cca17745cbdf193a9b16537efb68fac8","fastWithdrawAccountId":"0","fastWithdrawAccountL2Key":"0x0","fastWithdrawMaxAmount":"0","fastWithdrawRegistryAddress":"0x0000000000000000000000000000000000000000","feeAccountId":"751487024678044377","fundingValidityPeriod":86400,"isolatedMarginSignPermission":"","isolatedMarginSigner":"","maxFundingRate":12000,"ordersTreeHeight":0,"poolAccountId":"0","poolAccountL2Key":"0x0","positionsTreeHeight":0,"priceValidityPeriod":86400},"multiChain":{"chainList":[{"blockTime":"12","chain":"Edge","chainIconUrl":"https://static.edgex.exchange/icons/coin/EDGEX.png","chainId":"3343","contractAddress":"","depositGasFeeLess":false,"feeLess":false,"feeRate":"","gasLess":false,"gasToken":"ETH","minFee":"","rpcUrl":"https://edge-rpc.example.invalid","tokenList":[{"decimals":"6","fixedRate":"","iconUrl":"https://static.edgex.exchange/icons/coin/USDC.png","pullOff":false,"token":"USDC","tokenAddress":"0x98d2919b9A214E6Fa5384AC81E6864bA686Ad74c","withdrawEnable":true}],"txConfirm":"10","webTxUrl":"https://edge-explorer.example.invalid/tx/","withdrawGasFeeLess":false}]}}],"dataType":"Snapshot"}}"#;
    let ws_meta = serde_json::from_str::<WsPublicMessage>(ws_metadata_snap)
      .unwrap()
      .unwrap_quote_event()
      .into_payload()
      .unwrap_metadata();
    assert_eq!(ws_meta.len(), 1);
    assert_eq!(
      ws_meta[0].contract_list()[0]
        .oracle_price_signed_asset_ids()
        .as_slice(),
      &[Utf8Bytes::from_static("BTCUSD")]
    );
    assert_eq!(
      ws_meta[0].contract_list()[0].oracle_price_signers().len(),
      1
    );
    assert!(ws_meta[0].contract_display_aliases().is_none());

    let gateway_err_raw = r#"{"code":"GATEWAY_HEADER_REQUIRED","data":null,"errorParam":null,"msg":"header required : 'X-edgeX-Api-Key'","requestTime":"1798210064824","responseTime":"1798210064824","traceId":""}"#;
    let gateway_env: ApiResponse<Empty> = serde_json::from_str(gateway_err_raw).unwrap();
    let EnvelopeError::Api(gateway_api) = gateway_env.into_data().unwrap_err() else {
      panic!("expected Api error");
    };
    assert_eq!(gateway_api.code(), &ResponseCode::GatewayHeaderRequired);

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
      serde_json::from_value::<WsPong>(serde_json::to_value(pong_ooo).unwrap()).unwrap(),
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
    assert!(serde_json::from_str::<LiquidityLevel>(r#""ULTRA""#).is_err());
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

    let liq: LiquidityLevel = serde_json::from_str(r#""ULTRA""#).unwrap();
    assert!(liq.is_other());
    assert_eq!(serde_json::to_string(&liq).unwrap(), r#""ULTRA""#);

    let ws_pub: WsPublicMessage = serde_json::from_str(
      r#"{"content":{"channel":"metadata","dataType":"Snapshot","data":[],"future":true},"futureOuter":1,"type":"quote-event"}"#,
    )
    .unwrap();
    assert!(ws_pub.is_quote_event());
  }

  #[test]
  fn utils_serde_codecs_buffered_value_and_edge_cases() {
    use std::{boxed::Box, collections::BTreeMap, string::String, vec, vec::Vec};

    use serde::{Deserialize as _, de::IntoDeserializer as _};

    use crate::{
      PageOffset,
      rest::meta::GlobalConfig,
      utils::serde::{
        BufferedDeserializer, BufferedValue, account_id_as_int, contract_id_as_int,
        opt_decimal_empty_as_none, opt_evm_address_empty_as_none, opt_hex_data_empty_as_none,
        opt_hex_u64_empty_as_none, opt_page_offset_empty_as_none, opt_string_map,
        opt_ts_ms_empty_as_none, opt_u32_str_or_num, opt_u64_id_empty_as_none, opt_u64_str_or_num,
        ts_ms_as_int, u64_str_or_num,
      },
    };

    enum CustomDe {
      None,
      Unit,
      Some(Box<Self>),
      Bool(bool),
      I64(i64),
      U64(u64),
      I128(i128),
      U128(u128),
      F64(f64),
      Char(char),
      Str(&'static str),
      OwnedStr(String),
      Bytes(&'static [u8]),
      ByteBuf(Vec<u8>),
      Newtype(Box<Self>),
      Seq(Vec<Self>),
      Map(Vec<(Self, Self)>),
      EnumStr(&'static str),
    }

    impl serde::de::IntoDeserializer<'_, serde_json::Error> for CustomDe {
      type Deserializer = Self;

      fn into_deserializer(self) -> Self::Deserializer {
        self
      }
    }

    impl<'de> serde::Deserializer<'de> for CustomDe {
      type Error = serde_json::Error;

      fn deserialize_any<V: serde::de::Visitor<'de>>(
        self,
        visitor: V,
      ) -> Result<V::Value, Self::Error> {
        match self {
          Self::None => visitor.visit_none(),
          Self::Unit => visitor.visit_unit(),
          Self::Some(inner) => visitor.visit_some(*inner),
          Self::Bool(v) => visitor.visit_bool(v),
          Self::I64(v) => visitor.visit_i64(v),
          Self::U64(v) => visitor.visit_u64(v),
          Self::I128(v) => visitor.visit_i128(v),
          Self::U128(v) => visitor.visit_u128(v),
          Self::F64(v) => visitor.visit_f64(v),
          Self::Char(v) => visitor.visit_char(v),
          Self::Str(v) => visitor.visit_str(v),
          Self::OwnedStr(v) => visitor.visit_string(v),
          Self::Bytes(v) => visitor.visit_bytes(v),
          Self::ByteBuf(v) => visitor.visit_byte_buf(v),
          Self::Newtype(inner) => visitor.visit_newtype_struct(*inner),
          Self::Seq(items) => {
            visitor.visit_seq(serde::de::value::SeqDeserializer::new(items.into_iter()))
          }
          Self::Map(entries) => {
            visitor.visit_map(serde::de::value::MapDeserializer::new(entries.into_iter()))
          }
          Self::EnumStr(s) => {
            visitor.visit_enum(serde::de::value::StringDeserializer::new(String::from(s)))
          }
        }
      }

      serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf option unit unit_struct newtype_struct seq tuple tuple_struct
        map struct enum identifier ignored_any
      }
    }

    // Exercise serialize for all 14 internal serde codecs (both Some and None).
    #[derive(serde::Serialize)]
    struct AllCodecsSer {
      #[serde(with = "crate::utils::serde::u64_str_or_num")]
      a: u64,
      #[serde(with = "crate::utils::serde::opt_u64_str_or_num")]
      b: Option<u64>,
      #[serde(with = "crate::utils::serde::opt_u32_str_or_num")]
      c: Option<u32>,
      #[serde(with = "crate::utils::serde::opt_u64_id_empty_as_none")]
      d: Option<CoinId>,
      #[serde(with = "crate::utils::serde::contract_id_as_int")]
      e: ContractId,
      #[serde(with = "crate::utils::serde::account_id_as_int")]
      f: AccountId,
      #[serde(with = "crate::utils::serde::ts_ms_as_int")]
      g: TimestampMs,
      #[serde(with = "crate::utils::serde::opt_ts_ms_empty_as_none")]
      h: Option<TimestampMs>,
      #[serde(with = "crate::utils::serde::opt_decimal_empty_as_none")]
      i: Option<Decimal>,
      #[serde(with = "crate::utils::serde::opt_page_offset_empty_as_none")]
      j: Option<PageOffset>,
      #[serde(with = "crate::utils::serde::opt_evm_address_empty_as_none")]
      k: Option<EvmAddress>,
      #[serde(with = "crate::utils::serde::opt_hex_data_empty_as_none")]
      l: Option<HexData>,
      #[serde(with = "crate::utils::serde::opt_hex_u64_empty_as_none")]
      m: Option<HexU64>,
      #[serde(with = "crate::utils::serde::opt_string_map")]
      n: Option<BTreeMap<Utf8Bytes, Utf8Bytes>>,
    }

    let mut smap = BTreeMap::new();
    smap.insert(Utf8Bytes::from_static("k"), Utf8Bytes::from_static("v"));
    let all_some = AllCodecsSer {
      a: 7,
      b: Some(8),
      c: Some(9),
      d: Some(CoinId::new(1000)),
      e: ContractId::new(30_000_001),
      f: AccountId::new(42),
      g: TimestampMs::new(1_000),
      h: Some(TimestampMs::new(2_000)),
      i: Some(Decimal::ONE),
      j: Some(PageOffset::from_static("cur")),
      k: Some(EvmAddress::from_static(EvmAddress::ZERO_STR)),
      l: Some(HexData::from_static("0xab")),
      m: Some(HexU64::new(16)),
      n: Some(smap),
    };
    let some_json = serde_json::to_string(&all_some).unwrap();
    assert!(some_json.contains(r#""a":"7""#));
    assert!(some_json.contains(r#""m":"0x10""#));

    let all_none = AllCodecsSer {
      a: 0,
      b: None,
      c: None,
      d: None,
      e: ContractId::new(0),
      f: AccountId::new(0),
      g: TimestampMs::ZERO,
      h: None,
      i: None,
      j: None,
      k: None,
      l: None,
      m: None,
      n: None,
    };
    let none_json = serde_json::to_string(&all_none).unwrap();
    assert!(none_json.contains(r#""n":null"#));

    // 1. u64_str_or_num
    assert_eq!(u64_str_or_num::deserialize(CustomDe::U64(5)).unwrap(), 5);
    assert_eq!(u64_str_or_num::deserialize(CustomDe::I64(6)).unwrap(), 6);
    assert!(u64_str_or_num::deserialize(CustomDe::I64(-1)).is_err());
    assert_eq!(u64_str_or_num::deserialize(CustomDe::Str("7")).unwrap(), 7);
    assert!(u64_str_or_num::deserialize(CustomDe::Str("bad")).is_err());
    assert!(u64_str_or_num::deserialize(CustomDe::Bool(true)).is_err());

    // 2. opt_u64_str_or_num
    assert_eq!(
      opt_u64_str_or_num::deserialize(CustomDe::None).unwrap(),
      None
    );
    assert_eq!(
      opt_u64_str_or_num::deserialize(CustomDe::Unit).unwrap(),
      None
    );
    assert!(opt_u64_str_or_num::deserialize(CustomDe::Bool(true)).is_err());
    assert_eq!(
      opt_u64_str_or_num::deserialize(CustomDe::Some(Box::new(CustomDe::None))).unwrap(),
      None
    );
    assert_eq!(
      opt_u64_str_or_num::deserialize(CustomDe::Some(Box::new(CustomDe::Unit))).unwrap(),
      None
    );
    assert_eq!(
      opt_u64_str_or_num::deserialize(CustomDe::Some(Box::new(CustomDe::U64(9)))).unwrap(),
      Some(9)
    );
    assert_eq!(
      opt_u64_str_or_num::deserialize(CustomDe::Some(Box::new(CustomDe::I64(10)))).unwrap(),
      Some(10)
    );
    assert!(opt_u64_str_or_num::deserialize(CustomDe::Some(Box::new(CustomDe::I64(-1)))).is_err());
    assert_eq!(
      opt_u64_str_or_num::deserialize(CustomDe::Some(Box::new(CustomDe::Str("")))).unwrap(),
      None
    );
    assert_eq!(
      opt_u64_str_or_num::deserialize(CustomDe::Some(Box::new(CustomDe::Str("11")))).unwrap(),
      Some(11)
    );
    assert!(
      opt_u64_str_or_num::deserialize(CustomDe::Some(Box::new(CustomDe::Str("bad")))).is_err()
    );
    assert!(
      opt_u64_str_or_num::deserialize(CustomDe::Some(Box::new(CustomDe::Bool(true)))).is_err()
    );

    // 3. opt_u32_str_or_num
    assert_eq!(
      opt_u32_str_or_num::deserialize(CustomDe::None).unwrap(),
      None
    );
    assert_eq!(
      opt_u32_str_or_num::deserialize(CustomDe::Some(Box::new(CustomDe::U64(12)))).unwrap(),
      Some(12)
    );
    assert!(
      opt_u32_str_or_num::deserialize(CustomDe::Some(Box::new(CustomDe::U64(u64::MAX)))).is_err()
    );

    // 4-6. opt_u64_id_empty_as_none, contract_id_as_int, account_id_as_int
    assert_eq!(
      opt_u64_id_empty_as_none::deserialize::<CoinId, _>(CustomDe::None).unwrap(),
      None
    );
    assert_eq!(
      opt_u64_id_empty_as_none::deserialize::<CoinId, _>(CustomDe::Some(Box::new(CustomDe::Str(
        "1000"
      ))))
      .unwrap(),
      Some(CoinId::new(1000))
    );
    assert_eq!(
      contract_id_as_int::deserialize(CustomDe::Str("30000001")).unwrap(),
      ContractId::new(30_000_001)
    );
    assert_eq!(
      account_id_as_int::deserialize(CustomDe::Str("42")).unwrap(),
      AccountId::new(42)
    );

    // 7. ts_ms_as_int
    assert_eq!(
      ts_ms_as_int::deserialize(CustomDe::I64(-5)).unwrap(),
      TimestampMs::new(-5)
    );
    assert_eq!(
      ts_ms_as_int::deserialize(CustomDe::U64(5)).unwrap(),
      TimestampMs::new(5)
    );
    assert!(ts_ms_as_int::deserialize(CustomDe::U64(u64::MAX)).is_err());
    assert_eq!(
      ts_ms_as_int::deserialize(CustomDe::Str("15")).unwrap(),
      TimestampMs::new(15)
    );
    assert!(ts_ms_as_int::deserialize(CustomDe::Str("bad")).is_err());
    assert!(ts_ms_as_int::deserialize(CustomDe::Bool(true)).is_err());

    // 8. opt_ts_ms_empty_as_none
    assert_eq!(
      opt_ts_ms_empty_as_none::deserialize(CustomDe::None).unwrap(),
      None
    );
    assert_eq!(
      opt_ts_ms_empty_as_none::deserialize(CustomDe::Unit).unwrap(),
      None
    );
    assert!(opt_ts_ms_empty_as_none::deserialize(CustomDe::Bool(true)).is_err());
    assert_eq!(
      opt_ts_ms_empty_as_none::deserialize(CustomDe::Some(Box::new(CustomDe::None))).unwrap(),
      None
    );
    assert_eq!(
      opt_ts_ms_empty_as_none::deserialize(CustomDe::Some(Box::new(CustomDe::Unit))).unwrap(),
      None
    );
    assert_eq!(
      opt_ts_ms_empty_as_none::deserialize(CustomDe::Some(Box::new(CustomDe::I64(-1)))).unwrap(),
      Some(TimestampMs::new(-1))
    );
    assert_eq!(
      opt_ts_ms_empty_as_none::deserialize(CustomDe::Some(Box::new(CustomDe::U64(20)))).unwrap(),
      Some(TimestampMs::new(20))
    );
    assert!(
      opt_ts_ms_empty_as_none::deserialize(CustomDe::Some(Box::new(CustomDe::U64(u64::MAX))))
        .is_err()
    );
    assert_eq!(
      opt_ts_ms_empty_as_none::deserialize(CustomDe::Some(Box::new(CustomDe::Str("")))).unwrap(),
      None
    );
    assert_eq!(
      opt_ts_ms_empty_as_none::deserialize(CustomDe::Some(Box::new(CustomDe::Str("21")))).unwrap(),
      Some(TimestampMs::new(21))
    );
    assert!(
      opt_ts_ms_empty_as_none::deserialize(CustomDe::Some(Box::new(CustomDe::Str("bad")))).is_err()
    );
    assert!(
      opt_ts_ms_empty_as_none::deserialize(CustomDe::Some(Box::new(CustomDe::Bool(true)))).is_err()
    );

    // 9. opt_decimal_empty_as_none (including scientific notation fallback!)
    assert_eq!(
      opt_decimal_empty_as_none::deserialize(CustomDe::None).unwrap(),
      None
    );
    assert_eq!(
      opt_decimal_empty_as_none::deserialize(CustomDe::Unit).unwrap(),
      None
    );
    assert!(opt_decimal_empty_as_none::deserialize(CustomDe::Bool(true)).is_err());
    assert_eq!(
      opt_decimal_empty_as_none::deserialize(CustomDe::Some(Box::new(CustomDe::None))).unwrap(),
      None
    );
    assert_eq!(
      opt_decimal_empty_as_none::deserialize(CustomDe::Some(Box::new(CustomDe::Unit))).unwrap(),
      None
    );
    assert_eq!(
      opt_decimal_empty_as_none::deserialize(CustomDe::Some(Box::new(CustomDe::Str("")))).unwrap(),
      None
    );
    assert_eq!(
      opt_decimal_empty_as_none::deserialize(CustomDe::Some(Box::new(CustomDe::Str("1e-5"))))
        .unwrap(),
      Some(Decimal::from_str_exact("0.00001").unwrap())
    );
    assert!(
      opt_decimal_empty_as_none::deserialize(CustomDe::Some(Box::new(CustomDe::Str("bad"))))
        .is_err()
    );
    assert!(
      opt_decimal_empty_as_none::deserialize(CustomDe::Some(Box::new(CustomDe::Bool(true))))
        .is_err()
    );

    // 10-12. opt_{page_offset,evm_address,hex_data}_empty_as_none
    assert_eq!(
      opt_page_offset_empty_as_none::deserialize(CustomDe::Some(Box::new(CustomDe::Str(""))))
        .unwrap(),
      None
    );
    assert_eq!(
      opt_evm_address_empty_as_none::deserialize(CustomDe::Some(Box::new(CustomDe::Str(""))))
        .unwrap(),
      None
    );
    assert_eq!(
      opt_hex_data_empty_as_none::deserialize(CustomDe::Some(Box::new(CustomDe::Str("")))).unwrap(),
      None
    );
    assert_eq!(
      opt_hex_data_empty_as_none::deserialize(CustomDe::Some(Box::new(CustomDe::Str("0xab"))))
        .unwrap(),
      Some(HexData::from_static("0xab"))
    );

    // 13. opt_hex_u64_empty_as_none
    assert_eq!(
      opt_hex_u64_empty_as_none::deserialize(CustomDe::None).unwrap(),
      None
    );
    assert_eq!(
      opt_hex_u64_empty_as_none::deserialize(CustomDe::Unit).unwrap(),
      None
    );
    assert!(opt_hex_u64_empty_as_none::deserialize(CustomDe::Bool(true)).is_err());
    assert_eq!(
      opt_hex_u64_empty_as_none::deserialize(CustomDe::Some(Box::new(CustomDe::None))).unwrap(),
      None
    );
    assert_eq!(
      opt_hex_u64_empty_as_none::deserialize(CustomDe::Some(Box::new(CustomDe::Unit))).unwrap(),
      None
    );
    assert_eq!(
      opt_hex_u64_empty_as_none::deserialize(CustomDe::Some(Box::new(CustomDe::U64(16)))).unwrap(),
      Some(HexU64::new(16))
    );
    assert_eq!(
      opt_hex_u64_empty_as_none::deserialize(CustomDe::Some(Box::new(CustomDe::I64(16)))).unwrap(),
      Some(HexU64::new(16))
    );
    assert!(
      opt_hex_u64_empty_as_none::deserialize(CustomDe::Some(Box::new(CustomDe::I64(-1)))).is_err()
    );
    assert_eq!(
      opt_hex_u64_empty_as_none::deserialize(CustomDe::Some(Box::new(CustomDe::Str("")))).unwrap(),
      None
    );
    assert!(
      opt_hex_u64_empty_as_none::deserialize(CustomDe::Some(Box::new(CustomDe::Str("bad"))))
        .is_err()
    );
    assert!(
      opt_hex_u64_empty_as_none::deserialize(CustomDe::Some(Box::new(CustomDe::Bool(true))))
        .is_err()
    );

    // 14. opt_string_map (all scalar types, unit/none, and expecting errors)
    assert_eq!(opt_string_map::deserialize(CustomDe::None).unwrap(), None);
    assert_eq!(opt_string_map::deserialize(CustomDe::Unit).unwrap(), None);
    assert!(opt_string_map::deserialize(CustomDe::Bool(true)).is_err());
    assert!(opt_string_map::deserialize(CustomDe::Some(Box::new(CustomDe::Bool(true)))).is_err());
    assert!(
      opt_string_map::deserialize(CustomDe::Some(Box::new(CustomDe::Map(vec![(
        CustomDe::Str("k"),
        CustomDe::Seq(vec![]),
      )]))))
      .is_err()
    );
    let parsed_map = opt_string_map::deserialize(CustomDe::Some(Box::new(CustomDe::Map(vec![
      (CustomDe::Str("s"), CustomDe::Str("v")),
      (CustomDe::Str("os"), CustomDe::OwnedStr(String::from("ov"))),
      (CustomDe::Str("i"), CustomDe::I64(-7)),
      (CustomDe::Str("u"), CustomDe::U64(7)),
      (CustomDe::Str("f"), CustomDe::F64(1.5)),
      (CustomDe::Str("t"), CustomDe::Bool(true)),
      (CustomDe::Str("fa"), CustomDe::Bool(false)),
      (CustomDe::Str("un"), CustomDe::Unit),
      (CustomDe::Str("nn"), CustomDe::None),
    ]))))
    .unwrap()
    .unwrap();
    assert_eq!(parsed_map.get(&Utf8Bytes::from_static("os")).unwrap(), "ov");
    assert_eq!(parsed_map.get(&Utf8Bytes::from_static("i")).unwrap(), "-7");
    assert_eq!(
      parsed_map.get(&Utf8Bytes::from_static("t")).unwrap(),
      "true"
    );
    assert_eq!(parsed_map.get(&Utf8Bytes::from_static("nn")).unwrap(), "");

    // BufferedValue & BufferedDeserializer complete variant and method coverage.
    assert!(matches!(
      BufferedValue::deserialize(CustomDe::None).unwrap(),
      BufferedValue::Null
    ));
    assert!(matches!(
      BufferedValue::deserialize(CustomDe::Unit).unwrap(),
      BufferedValue::Null
    ));
    assert!(matches!(
      BufferedValue::deserialize(CustomDe::Some(Box::new(CustomDe::Bool(true)))).unwrap(),
      BufferedValue::Bool(true)
    ));
    assert!(matches!(
      BufferedValue::deserialize(CustomDe::I64(-3)).unwrap(),
      BufferedValue::I64(-3)
    ));
    assert!(matches!(
      BufferedValue::deserialize(CustomDe::U64(3)).unwrap(),
      BufferedValue::U64(3)
    ));
    assert!(matches!(
      BufferedValue::deserialize(CustomDe::I128(-4)).unwrap(),
      BufferedValue::I128(-4)
    ));
    assert!(matches!(
      BufferedValue::deserialize(CustomDe::U128(4)).unwrap(),
      BufferedValue::U128(4)
    ));
    assert!(matches!(
      BufferedValue::deserialize(CustomDe::F64(2.5)).unwrap(),
      BufferedValue::F64(_)
    ));
    assert!(matches!(
      BufferedValue::deserialize(CustomDe::Char('x')).unwrap(),
      BufferedValue::Char('x')
    ));
    assert!(matches!(
      BufferedValue::deserialize(CustomDe::Str("a")).unwrap(),
      BufferedValue::Str(_)
    ));
    assert!(matches!(
      BufferedValue::deserialize(CustomDe::OwnedStr(String::from("b"))).unwrap(),
      BufferedValue::Str(_)
    ));
    assert!(matches!(
      BufferedValue::deserialize(CustomDe::Bytes(b"hi")).unwrap(),
      BufferedValue::Bytes(_)
    ));
    assert!(matches!(
      BufferedValue::deserialize(CustomDe::ByteBuf(vec![1, 2])).unwrap(),
      BufferedValue::Bytes(_)
    ));
    assert!(matches!(
      BufferedValue::deserialize(CustomDe::Newtype(Box::new(CustomDe::U64(9)))).unwrap(),
      BufferedValue::U64(9)
    ));
    assert!(matches!(
      BufferedValue::deserialize(CustomDe::Seq(vec![CustomDe::U64(1)])).unwrap(),
      BufferedValue::Seq(_)
    ));
    assert!(matches!(
      BufferedValue::deserialize(CustomDe::Map(vec![(CustomDe::Str("k"), CustomDe::U64(1))]))
        .unwrap(),
      BufferedValue::Map(_)
    ));
    assert!(BufferedValue::deserialize(CustomDe::EnumStr("bad")).is_err());

    struct ByteBufOut(Vec<u8>);
    impl<'de> serde::Deserialize<'de> for ByteBufOut {
      fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl serde::de::Visitor<'_> for V {
          type Value = ByteBufOut;
          fn expecting(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
            f.write_str("bytes")
          }
          fn visit_byte_buf<E: serde::de::Error>(self, v: Vec<u8>) -> Result<Self::Value, E> {
            Ok(ByteBufOut(v))
          }
        }
        d.deserialize_byte_buf(V)
      }
    }

    #[derive(Debug, PartialEq, Eq, serde::Deserialize)]
    struct WrapU64(u64);

    #[derive(Debug, PartialEq, Eq, serde::Deserialize)]
    enum SampleEnum {
      Unit,
      Val(u64),
    }

    BufferedValue::Null
      .deserialize_into::<(), serde_json::Error>()
      .unwrap();
    assert_eq!(
      BufferedValue::Null
        .deserialize_into::<Option<u64>, serde_json::Error>()
        .unwrap(),
      None
    );
    assert_eq!(
      BufferedValue::U64(7)
        .deserialize_into::<Option<u64>, serde_json::Error>()
        .unwrap(),
      Some(7)
    );
    assert!(
      BufferedValue::Bool(true)
        .deserialize_into::<bool, serde_json::Error>()
        .unwrap()
    );
    assert_eq!(
      BufferedValue::I64(-5)
        .deserialize_into::<i64, serde_json::Error>()
        .unwrap(),
      -5
    );
    assert_eq!(
      BufferedValue::I128(-6)
        .deserialize_into::<i128, serde_json::Error>()
        .unwrap(),
      -6
    );
    assert_eq!(
      BufferedValue::U128(6)
        .deserialize_into::<u128, serde_json::Error>()
        .unwrap(),
      6
    );
    assert_eq!(
      BufferedValue::F64(1.5)
        .deserialize_into::<f64, serde_json::Error>()
        .unwrap()
        .to_bits(),
      1.5_f64.to_bits()
    );
    assert_eq!(
      BufferedValue::Char('c')
        .deserialize_into::<char, serde_json::Error>()
        .unwrap(),
      'c'
    );
    assert_eq!(
      BufferedValue::Str(String::from("ok"))
        .deserialize_into::<String, serde_json::Error>()
        .unwrap(),
      "ok"
    );
    assert_eq!(
      BufferedValue::Bytes(vec![9, 8])
        .deserialize_into::<ByteBufOut, serde_json::Error>()
        .unwrap()
        .0
        .as_slice(),
      &[9, 8]
    );
    assert_eq!(
      BufferedValue::U64(11)
        .deserialize_into::<WrapU64, serde_json::Error>()
        .unwrap(),
      WrapU64(11)
    );
    assert_eq!(
      BufferedValue::Str(String::from("Unit"))
        .deserialize_into::<SampleEnum, serde_json::Error>()
        .unwrap(),
      SampleEnum::Unit
    );
    assert_eq!(
      BufferedValue::Map(vec![(
        BufferedValue::Str(String::from("Val")),
        BufferedValue::U64(3)
      )])
      .deserialize_into::<SampleEnum, serde_json::Error>()
      .unwrap(),
      SampleEnum::Val(3)
    );
    assert!(
      BufferedValue::U64(3)
        .deserialize_into::<SampleEnum, serde_json::Error>()
        .is_err()
    );
    let _ = BufferedValue::U64(1)
      .deserialize_into::<serde::de::IgnoredAny, serde_json::Error>()
      .unwrap();
    let de: BufferedDeserializer<serde_json::Error> = BufferedValue::U64(13).into_deserializer();
    assert_eq!(u64::deserialize(de).unwrap(), 13);

    // Empty strict-serde non-string key error path.
    #[cfg(feature = "strict-serde")]
    assert!(Empty::deserialize(CustomDe::Map(vec![(CustomDe::U64(1), CustomDe::Unit)])).is_err());

    // Open enum serde error on non-string and visit_string (escaped string).
    assert!(serde_json::from_str::<ResponseCode>("123").is_err());
    #[cfg(feature = "strict-serde")]
    assert!(serde_json::from_str::<ResponseCode>(r#""FUTURE\u0021""#).is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert_eq!(
      serde_json::from_str::<ResponseCode>(r#""FUTURE\u0021""#).unwrap(),
      "FUTURE!"
    );

    // GlobalConfig::effective_chain_id fallback when native_chain_id is omitted.
    let g_fallback: GlobalConfig = serde_json::from_str(
      r#"{"appName":"edgeX","appEnv":"mainnet","appOnlySignOn":"https://pro.edgex.exchange","chainId":"0xd0f"}"#,
    )
    .unwrap();
    assert_eq!(g_fallback.effective_chain_id(), Some(HexU64::new(3343)));
  }

  #[test]
  fn ws_frames_serde_roundtrip_errors_and_strict_checks() {
    use std::boxed::Box;

    // WsPing & WsPong serde complete paths.
    let ping = WsPing::new(TimestampMs::new(1_000));
    let ping_json = serde_json::to_string(&ping).unwrap();
    assert_eq!(serde_json::from_str::<WsPing>(&ping_json).unwrap(), ping);
    for bad in [
      "123",
      r#"{"type":"ping","type":"ping","time":"1"}"#,
      r#"{"type":"ping","time":"1","time":"2"}"#,
      r#"{"type":"pong","time":"1"}"#,
      r#"{"time":"1"}"#,
      r#"{"type":"ping"}"#,
    ] {
      assert!(serde_json::from_str::<WsPing>(bad).is_err());
    }
    let ping_extra = r#"{"type":"ping","time":"1","extra":1}"#;
    #[cfg(feature = "strict-serde")]
    assert!(serde_json::from_str::<WsPing>(ping_extra).is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert_eq!(
      serde_json::from_str::<WsPing>(ping_extra).unwrap(),
      WsPing::new(TimestampMs::new(1))
    );

    for bad in [
      "123",
      r#"{"type":"pong","type":"pong","time":"1"}"#,
      r#"{"type":"pong","time":"1","time":"2"}"#,
      r#"{"type":"ping","time":"1"}"#,
      r#"{"time":"1"}"#,
      r#"{"type":"pong"}"#,
    ] {
      assert!(serde_json::from_str::<WsPong>(bad).is_err());
    }
    let pong_extra = r#"{"type":"pong","time":"1","extra":1}"#;
    #[cfg(feature = "strict-serde")]
    assert!(serde_json::from_str::<WsPong>(pong_extra).is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert_eq!(
      serde_json::from_str::<WsPong>(pong_extra).unwrap(),
      WsPong::new(TimestampMs::new(1))
    );

    // WsSubscribeRequest serde complete paths.
    let unsub_req = WsSubscribeRequest::unsubscribe("metadata");
    assert_eq!(
      serde_json::from_str::<WsSubscribeRequest>(&serde_json::to_string(&unsub_req).unwrap())
        .unwrap(),
      unsub_req
    );
    for bad in [
      "123",
      r#"{"type":"subscribe","type":"subscribe","channel":"m"}"#,
      r#"{"type":"subscribe","channel":"m","channel":"n"}"#,
      r#"{"type":"ping","channel":"m"}"#,
      r#"{"channel":"m"}"#,
      r#"{"type":"subscribe"}"#,
    ] {
      assert!(serde_json::from_str::<WsSubscribeRequest>(bad).is_err());
    }
    let sub_extra = r#"{"type":"subscribe","channel":"m","extra":1}"#;
    #[cfg(feature = "strict-serde")]
    assert!(serde_json::from_str::<WsSubscribeRequest>(sub_extra).is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert_eq!(
      serde_json::from_str::<WsSubscribeRequest>(sub_extra)
        .unwrap()
        .channel(),
      "m"
    );

    // WsClientMessage serde complete paths.
    for msg in [
      WsClientMessage::Subscribe(Utf8Bytes::from_static("metadata")),
      WsClientMessage::Unsubscribe(Utf8Bytes::from_static("metadata")),
      WsClientMessage::Ping(ping),
      WsClientMessage::Pong(WsPong::from_ping(&ping)),
    ] {
      let s = serde_json::to_string(&msg).unwrap();
      assert_eq!(serde_json::from_str::<WsClientMessage>(&s).unwrap(), msg);
    }
    for bad in [
      "123",
      r#"{"type":"ping","type":"ping","time":"1"}"#,
      r#"{"type":"subscribe","channel":"a","channel":"b"}"#,
      r#"{"type":"ping","time":"1","time":"2"}"#,
      r#"{"type":"bogus"}"#,
      r#"{"channel":"a"}"#,
      r#"{"type":"subscribe"}"#,
      r#"{"type":"unsubscribe"}"#,
      r#"{"type":"ping"}"#,
      r#"{"type":"pong"}"#,
    ] {
      assert!(serde_json::from_str::<WsClientMessage>(bad).is_err());
    }
    let cm_extra = r#"{"type":"ping","time":"1","extra":1}"#;
    #[cfg(feature = "strict-serde")]
    {
      assert!(serde_json::from_str::<WsClientMessage>(cm_extra).is_err());
      for cross in [
        r#"{"type":"subscribe","channel":"m","time":"1"}"#,
        r#"{"type":"unsubscribe","channel":"m","time":"1"}"#,
        r#"{"type":"ping","time":"1","channel":"m"}"#,
        r#"{"type":"pong","time":"1","channel":"m"}"#,
      ] {
        assert!(serde_json::from_str::<WsClientMessage>(cross).is_err());
      }
    }
    #[cfg(not(feature = "strict-serde"))]
    assert!(serde_json::from_str::<WsClientMessage>(cm_extra).is_ok());

    // TypedQuoteEvent serialize & deserialize (streaming + buffered) for all 6 channel prefixes.
    for (ch, payload) in [
      ("metadata", QuoteEventPayload::Metadata(ThinVec::empty())),
      (
        "ticker.30000001",
        QuoteEventPayload::Ticker(ThinVec::empty()),
      ),
      (
        "depth.30000001.15",
        QuoteEventPayload::Depth(ThinVec::empty()),
      ),
      (
        "trades.30000001",
        QuoteEventPayload::Trades(ThinVec::empty()),
      ),
      (
        "kline.LAST_PRICE.30000001.MINUTE_1",
        QuoteEventPayload::Kline(ThinVec::empty()),
      ),
      (
        "fundingRate.30000001",
        QuoteEventPayload::FundingRate(ThinVec::empty()),
      ),
    ] {
      let ev = TypedQuoteEvent::new(ch, WsDataType::Snapshot, payload);
      let s = serde_json::to_string(&ev).unwrap();
      assert_eq!(serde_json::from_str::<TypedQuoteEvent>(&s).unwrap(), ev);

      // Buffered path (`data` before `channel`).
      let buf_json = std::format!(r#"{{"data":[],"dataType":"Snapshot","channel":"{ch}"}}"#);
      assert_eq!(
        serde_json::from_str::<TypedQuoteEvent>(&buf_json).unwrap(),
        ev
      );
    }
    for bad in [
      "123",
      r#"{"channel":"bogus.1","dataType":"Snapshot","data":[]}"#,
      r#"{"data":[],"dataType":"Snapshot","channel":"bogus.1"}"#,
      r#"{"channel":"metadata","channel":"metadata","dataType":"Snapshot","data":[]}"#,
      r#"{"channel":"metadata","dataType":"Snapshot","dataType":"Changed","data":[]}"#,
      r#"{"channel":"metadata","dataType":"Snapshot","data":[],"data":[]}"#,
      r#"{"dataType":"Snapshot","data":[]}"#,
      r#"{"channel":"metadata","data":[]}"#,
      r#"{"channel":"metadata","dataType":"Snapshot"}"#,
    ] {
      assert!(serde_json::from_str::<TypedQuoteEvent>(bad).is_err());
    }

    // WsPublicMessage complete serialize & deserialize paths.
    let full_ws_err = WsError::new()
      .with_code(ResponseCode::InvalidParameter)
      .with_msg(Utf8Bytes::from_static("oops"))
      .with_channel(Utf8Bytes::from_static("ticker.1"))
      .with_request(Utf8Bytes::from_static("req"))
      .with_content(Utf8Bytes::from_static("detail"));
    for msg in [
      WsPublicMessage::Connected(
        WsConnected::new(SessionId::from_static("s1")).with_time(TimestampMs::new(10)),
      ),
      WsPublicMessage::Subscribed(
        WsSubscribed::new("metadata").with_request(Utf8Bytes::from_static("r1")),
      ),
      WsPublicMessage::Unsubscribed(
        WsUnsubscribed::new("metadata").with_request(Utf8Bytes::from_static("r2")),
      ),
      WsPublicMessage::Error(Box::new(full_ws_err.clone())),
      WsPublicMessage::Error(Box::new(WsError::new())),
    ] {
      let s = serde_json::to_string(&msg).unwrap();
      assert_eq!(serde_json::from_str::<WsPublicMessage>(&s).unwrap(), msg);
    }
    // Streaming error with `message` alias and buffered error with `content` first.
    let pub_err_stream: WsPublicMessage = serde_json::from_str(
      r#"{"type":"error","code":"INVALID_PARAMETER","message":"oops","channel":"m","request":"r","content":"detail"}"#,
    )
    .unwrap();
    assert_eq!(pub_err_stream.unwrap_error().content(), Some("detail"));
    let pub_err_buf: WsPublicMessage =
      serde_json::from_str(r#"{"content":"detail","type":"error"}"#).unwrap();
    assert_eq!(pub_err_buf.unwrap_error().content(), Some("detail"));

    for bad in [
      "123",
      r#"{"sid":"s1"}"#,
      r#"{"type":"bogus"}"#,
      r#"{"type":"connected","type":"connected","sid":"s1"}"#,
      r#"{"type":"connected","sid":"s1","sid":"s2"}"#,
      r#"{"type":"ping","time":"1","time":"2"}"#,
      r#"{"type":"subscribed","channel":"a","channel":"b"}"#,
      r#"{"type":"subscribed","channel":"a","request":"r1","request":"r2"}"#,
      r#"{"type":"error","code":"SUCCESS","code":"SUCCESS"}"#,
      r#"{"type":"error","msg":"a","message":"b"}"#,
      r#"{"type":"error","content":"a","content":"b"}"#,
      r#"{"type":"connected"}"#,
      r#"{"type":"subscribed"}"#,
      r#"{"type":"unsubscribed"}"#,
      r#"{"type":"quote-event"}"#,
      r#"{"type":"ping"}"#,
      r#"{"type":"pong"}"#,
    ] {
      assert!(serde_json::from_str::<WsPublicMessage>(bad).is_err());
    }
    let pub_content_on_conn = r#"{"type":"connected","sid":"s1","content":"ignored"}"#;
    #[cfg(feature = "strict-serde")]
    {
      assert!(serde_json::from_str::<WsPublicMessage>(pub_content_on_conn).is_err());
      assert!(
        serde_json::from_str::<WsPublicMessage>(r#"{"type":"ping","time":"1","extra":1}"#).is_err()
      );
      for cross in [
        r#"{"type":"connected","sid":"s1","channel":"c"}"#,
        r#"{"type":"connected","sid":"s1","request":"r"}"#,
        r#"{"type":"connected","sid":"s1","code":"SUCCESS"}"#,
        r#"{"type":"connected","sid":"s1","msg":"m"}"#,
        r#"{"type":"subscribed","channel":"c","sid":"s1"}"#,
        r#"{"type":"subscribed","channel":"c","time":"1"}"#,
        r#"{"type":"subscribed","channel":"c","code":"SUCCESS"}"#,
        r#"{"type":"subscribed","channel":"c","msg":"m"}"#,
        r#"{"content":"x","type":"subscribed","channel":"c"}"#,
        r#"{"type":"unsubscribed","channel":"c","sid":"s1"}"#,
        r#"{"type":"unsubscribed","channel":"c","time":"1"}"#,
        r#"{"type":"unsubscribed","channel":"c","code":"SUCCESS"}"#,
        r#"{"type":"unsubscribed","channel":"c","msg":"m"}"#,
        r#"{"content":"x","type":"unsubscribed","channel":"c"}"#,
        r#"{"type":"quote-event","content":{"channel":"metadata","dataType":"Snapshot","data":[]},"sid":"s1"}"#,
        r#"{"type":"quote-event","content":{"channel":"metadata","dataType":"Snapshot","data":[]},"time":"1"}"#,
        r#"{"type":"quote-event","content":{"channel":"metadata","dataType":"Snapshot","data":[]},"request":"r"}"#,
        r#"{"type":"quote-event","content":{"channel":"metadata","dataType":"Snapshot","data":[]},"code":"SUCCESS"}"#,
        r#"{"type":"quote-event","content":{"channel":"metadata","dataType":"Snapshot","data":[]},"msg":"m"}"#,
        r#"{"type":"ping","time":"1","sid":"s1"}"#,
        r#"{"type":"ping","time":"1","channel":"c"}"#,
        r#"{"type":"ping","time":"1","request":"r"}"#,
        r#"{"type":"ping","time":"1","code":"SUCCESS"}"#,
        r#"{"type":"ping","time":"1","msg":"m"}"#,
        r#"{"content":"x","type":"ping","time":"1"}"#,
        r#"{"type":"pong","time":"1","sid":"s1"}"#,
        r#"{"type":"pong","time":"1","channel":"c"}"#,
        r#"{"type":"pong","time":"1","request":"r"}"#,
        r#"{"type":"pong","time":"1","code":"SUCCESS"}"#,
        r#"{"type":"pong","time":"1","msg":"m"}"#,
        r#"{"content":"x","type":"pong","time":"1"}"#,
        r#"{"type":"error","sid":"s1"}"#,
        r#"{"type":"error","time":"1"}"#,
      ] {
        assert!(
          serde_json::from_str::<WsPublicMessage>(cross).is_err(),
          "expected strict rejection for {cross}"
        );
      }
    }
    #[cfg(not(feature = "strict-serde"))]
    assert!(serde_json::from_str::<WsPublicMessage>(pub_content_on_conn).is_ok());

    // WsPrivateMessage complete serialize & deserialize paths.
    for msg in [
      WsPrivateMessage::Connected(WsConnected::new(SessionId::from_static("s1"))),
      WsPrivateMessage::Connected(
        WsConnected::new(SessionId::from_static("s2")).with_time(TimestampMs::new(20)),
      ),
      WsPrivateMessage::Ping(ping),
      WsPrivateMessage::Pong(WsPong::from_ping(&ping)),
      WsPrivateMessage::Error(Box::new(full_ws_err)),
      WsPrivateMessage::Error(Box::new(WsError::new())),
    ] {
      let s = serde_json::to_string(&msg).unwrap();
      assert_eq!(serde_json::from_str::<WsPrivateMessage>(&s).unwrap(), msg);
    }
    let priv_err_stream: WsPrivateMessage = serde_json::from_str(
      r#"{"type":"error","code":"SIGNATURE_ERROR","message":"bad","channel":"c","request":"r","content":"detail"}"#,
    )
    .unwrap();
    assert_eq!(priv_err_stream.unwrap_error().content(), Some("detail"));
    assert_eq!(
      serde_json::from_str::<WsPrivateMessage>(
        r#"{"type":"trade-event","content":{"event":"Snapshot","version":1,"time":1000,"accountId":0,"data":{}}}"#
      )
      .unwrap()
      .wire_type(),
      "trade-event"
    );

    for bad in [
      "123",
      r#"{"sid":"s1"}"#,
      r#"{"type":"bogus"}"#,
      r#"{"type":"connected","type":"connected","sid":"s1"}"#,
      r#"{"type":"connected","sid":"s1","sid":"s2"}"#,
      r#"{"type":"ping","time":"1","time":"2"}"#,
      r#"{"type":"error","channel":"a","channel":"b"}"#,
      r#"{"type":"error","request":"r1","request":"r2"}"#,
      r#"{"type":"error","code":"SUCCESS","code":"SUCCESS"}"#,
      r#"{"type":"error","msg":"a","message":"b"}"#,
      r#"{"type":"error","content":"a","content":"b"}"#,
      r#"{"type":"connected"}"#,
      r#"{"type":"trade-event"}"#,
      r#"{"type":"ping"}"#,
      r#"{"type":"pong"}"#,
    ] {
      assert!(serde_json::from_str::<WsPrivateMessage>(bad).is_err());
    }
    let priv_content_on_conn = r#"{"type":"connected","sid":"s1","content":"ignored"}"#;
    #[cfg(feature = "strict-serde")]
    {
      assert!(serde_json::from_str::<WsPrivateMessage>(priv_content_on_conn).is_err());
      assert!(
        serde_json::from_str::<WsPrivateMessage>(r#"{"type":"ping","time":"1","extra":1}"#)
          .is_err()
      );
      for cross in [
        r#"{"type":"connected","sid":"s1","channel":"c"}"#,
        r#"{"type":"connected","sid":"s1","request":"r"}"#,
        r#"{"type":"connected","sid":"s1","code":"SUCCESS"}"#,
        r#"{"type":"connected","sid":"s1","msg":"m"}"#,
        r#"{"content":"x","type":"connected","sid":"s1"}"#,
        r#"{"type":"trade-event","content":{"event":"Snapshot","version":1,"time":1,"accountId":0,"data":{}},"sid":"s1"}"#,
        r#"{"type":"trade-event","content":{"event":"Snapshot","version":1,"time":1,"accountId":0,"data":{}},"time":"1"}"#,
        r#"{"type":"trade-event","content":{"event":"Snapshot","version":1,"time":1,"accountId":0,"data":{}},"channel":"c"}"#,
        r#"{"type":"trade-event","content":{"event":"Snapshot","version":1,"time":1,"accountId":0,"data":{}},"request":"r"}"#,
        r#"{"type":"trade-event","content":{"event":"Snapshot","version":1,"time":1,"accountId":0,"data":{}},"code":"SUCCESS"}"#,
        r#"{"type":"trade-event","content":{"event":"Snapshot","version":1,"time":1,"accountId":0,"data":{}},"msg":"m"}"#,
        r#"{"type":"ping","time":"1","sid":"s1"}"#,
        r#"{"type":"ping","time":"1","channel":"c"}"#,
        r#"{"type":"ping","time":"1","request":"r"}"#,
        r#"{"type":"ping","time":"1","code":"SUCCESS"}"#,
        r#"{"type":"ping","time":"1","msg":"m"}"#,
        r#"{"content":"x","type":"ping","time":"1"}"#,
        r#"{"type":"pong","time":"1","sid":"s1"}"#,
        r#"{"type":"pong","time":"1","channel":"c"}"#,
        r#"{"type":"pong","time":"1","request":"r"}"#,
        r#"{"type":"pong","time":"1","code":"SUCCESS"}"#,
        r#"{"type":"pong","time":"1","msg":"m"}"#,
        r#"{"content":"x","type":"pong","time":"1"}"#,
        r#"{"type":"error","sid":"s1"}"#,
        r#"{"type":"error","time":"1"}"#,
      ] {
        assert!(
          serde_json::from_str::<WsPrivateMessage>(cross).is_err(),
          "expected strict rejection for {cross}"
        );
      }
    }
    #[cfg(not(feature = "strict-serde"))]
    assert!(serde_json::from_str::<WsPrivateMessage>(priv_content_on_conn).is_ok());
  }
}
