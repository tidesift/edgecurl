//! Public unauthenticated edgeX V2 REST operations (`/api/v2/public/*`).

use core::fmt::Write as _;
use std::string::String;

use edgecurl_types::{
  ContractId, DepthLevel, KlineInterval, KlinePriceType, PageData, PageOffset, ThinVec,
  TimestampMs, Utf8Bytes,
  rest::{
    meta::{MetaData, ServerTime},
    quote::{FundingRate, Kline, MarketStatus, MultiContractKline, OrderBook, Ticker},
  },
};
use tidecurl_utils::{EncodedBody, HttpMethod, JsonCodec, QueryBuilder, utf8_from_string};
use vitrina::View;

use crate::{
  error::{DecodeError, EncodeError},
  http::operation::{AuthRequirement, EncodedRequest, HttpOperation, decode_edgex_response},
  network::EndpointHost,
};

pub(crate) fn encode_public_get(path_and_query: Utf8Bytes) -> EncodedRequest {
  EncodedRequest::new(
    EndpointHost::PerpsRest,
    HttpMethod::Get,
    path_and_query,
    EncodedBody::Empty,
    AuthRequirement::Public,
    1,
    true,
  )
}

/// Fetches server Unix epoch time in milliseconds (`GET /api/v2/public/meta/getServerTime`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, new(const, attrs(inline)))]
pub struct GetServerTime;

impl HttpOperation for GetServerTime {
  type Response = ServerTime;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(encode_public_get(Utf8Bytes::from_static(
      "/api/v2/public/meta/getServerTime",
    )))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_edgex_response(status, body, codec)
  }
}

/// Fetches global config, coins, perpetual contracts, bridge chains, campaign, and copy-trade
/// metadata (`GET /api/v2/public/meta/getMetaData`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, new(const, attrs(inline)))]
pub struct GetMetaData;

impl HttpOperation for GetMetaData {
  type Response = MetaData;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(encode_public_get(Utf8Bytes::from_static(
      "/api/v2/public/meta/getMetaData",
    )))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_edgex_response(status, body, codec)
  }
}

/// Fetches 24-hour market ticker statistics (`GET /api/v2/public/quote/getTicker?contractId=...`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetTicker {
  /// Target perpetual contract ID.
  contract_id: ContractId,
}

impl HttpOperation for GetTicker {
  type Response = ThinVec<Ticker>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut query = QueryBuilder::new();
    query.push_u64("contractId", self.contract_id.get());
    Ok(encode_public_get(utf8_from_string(
      query.finish("/api/v2/public/quote/getTicker"),
    )))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_edgex_response(status, body, codec)
  }
}

/// Fetches an L2 order book snapshot (`GET /api/v2/public/quote/getDepth?contractId=...&level=...`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetDepth {
  /// Target perpetual contract ID.
  contract_id: ContractId,
  /// Order book depth level (`15` or `200`).
  level: DepthLevel,
}

impl HttpOperation for GetDepth {
  type Response = ThinVec<OrderBook>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut query = QueryBuilder::new();
    query.push_u64("contractId", self.contract_id.get());
    query.push_u64("level", u64::from(self.level.as_u32()));
    Ok(encode_public_get(utf8_from_string(
      query.finish("/api/v2/public/quote/getDepth"),
    )))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_edgex_response(status, body, codec)
  }
}

/// Fetches cursor-paginated historical OHLCV candlesticks (`GET /api/v2/public/quote/getKline`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetKline {
  /// Target perpetual contract ID.
  contract_id: ContractId,
  /// Price series source (`LAST_PRICE`, `ORACLE_PRICE`, `INDEX_PRICE`, `MARK_PRICE`, etc.).
  price_type: KlinePriceType,
  /// Bar interval (`MINUTE_1`, `HOUR_1`, `DAY_1`, etc.).
  kline_type: KlineInterval,
  /// Page size limit (must be greater than zero).
  size: u32,
  /// Optional cursor offset token from the previous page's `next_page_offset_data`.
  #[view(option, default(value = None))]
  offset_data: Option<PageOffset>,
  /// Optional inclusive lower bar timestamp filter in Unix milliseconds.
  #[view(option, default(value = None))]
  filter_begin_kline_time_inclusive: Option<TimestampMs>,
  /// Optional exclusive upper bar timestamp filter in Unix milliseconds.
  #[view(option, default(value = None))]
  filter_end_kline_time_exclusive: Option<TimestampMs>,
}

impl HttpOperation for GetKline {
  type Response = PageData<Kline>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.size == 0 {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "kline page size must be greater than zero",
      )));
    }
    if let (Some(start), Some(end)) = (
      self.filter_begin_kline_time_inclusive,
      self.filter_end_kline_time_exclusive,
    ) && start > end
    {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "filter_begin_kline_time_inclusive must be <= filter_end_kline_time_exclusive",
      )));
    }
    let mut query = QueryBuilder::new();
    query.push_u64("contractId", self.contract_id.get());
    query.push_str("priceType", self.price_type.as_str());
    query.push_str("klineType", self.kline_type.as_str());
    query.push_u64("size", u64::from(self.size));
    if let Some(ref offset) = self.offset_data {
      query.push_str("offsetData", offset.as_str());
    }
    if let Some(start) = self.filter_begin_kline_time_inclusive {
      query.push_i64("filterBeginKlineTimeInclusive", start.as_millis());
    }
    if let Some(end) = self.filter_end_kline_time_exclusive {
      query.push_i64("filterEndKlineTimeExclusive", end.as_millis());
    }
    Ok(encode_public_get(utf8_from_string(
      query.finish("/api/v2/public/quote/getKline"),
    )))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_edgex_response(status, body, codec)
  }
}

/// Fetches candlesticks across multiple contracts in one batch request
/// (`GET /api/v2/public/quote/getMultiContractKline`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetMultiContractKline {
  /// Target perpetual contract IDs (must be non-empty).
  #[view(get(const = false))]
  contract_ids: ThinVec<ContractId>,
  /// Price series source.
  price_type: KlinePriceType,
  /// Bar interval.
  kline_type: KlineInterval,
  /// Number of bars per contract (must be greater than zero).
  size: u32,
}

impl HttpOperation for GetMultiContractKline {
  type Response = ThinVec<MultiContractKline>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.contract_ids.is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "contract_ids must not be empty",
      )));
    }
    if self.size == 0 {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "kline page size must be greater than zero",
      )));
    }
    let mut joined = String::new();
    for (idx, cid) in self.contract_ids.iter().enumerate() {
      if idx > 0 {
        joined.push(',');
      }
      let _ = write!(joined, "{}", cid.get());
    }
    let mut query = QueryBuilder::new();
    query.push_str("contractIdList", &joined);
    query.push_str("priceType", self.price_type.as_str());
    query.push_str("klineType", self.kline_type.as_str());
    query.push_u64("size", u64::from(self.size));
    Ok(encode_public_get(utf8_from_string(
      query.finish("/api/v2/public/quote/getMultiContractKline"),
    )))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_edgex_response(status, body, codec)
  }
}

/// Fetches Stock/FX trading-session open/closed status and circuit-breaker price bounds
/// (`GET /api/v2/public/quote/getMarketStatus`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(
  view = copy,
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetMarketStatus {
  /// Optional target contract ID (`None` returns global market status with `contractId = 0`).
  #[view(option, default(value = None))]
  contract_id: Option<ContractId>,
}

impl HttpOperation for GetMarketStatus {
  type Response = MarketStatus;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut query = QueryBuilder::new();
    if let Some(cid) = self.contract_id {
      query.push_u64("contractId", cid.get());
    }
    Ok(encode_public_get(utf8_from_string(
      query.finish("/api/v2/public/quote/getMarketStatus"),
    )))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_edgex_response(status, body, codec)
  }
}

/// Fetches the latest funding rate observation for `contract_id`
/// (`GET /api/v2/public/funding/getLatestFundingRate?contractId=...`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetLatestFundingRate {
  /// Target perpetual contract ID.
  contract_id: ContractId,
}

impl HttpOperation for GetLatestFundingRate {
  type Response = ThinVec<FundingRate>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut query = QueryBuilder::new();
    query.push_u64("contractId", self.contract_id.get());
    Ok(encode_public_get(utf8_from_string(
      query.finish("/api/v2/public/funding/getLatestFundingRate"),
    )))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_edgex_response(status, body, codec)
  }
}

/// Fetches cursor-paginated historical funding rates (`GET /api/v2/public/funding/getFundingRatePage`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetFundingRatePage {
  /// Target perpetual contract ID.
  contract_id: ContractId,
  /// Page size limit (must be greater than zero).
  size: u32,
  /// Optional cursor offset token from the previous page's `next_page_offset_data`.
  #[view(option, default(value = None))]
  offset_data: Option<PageOffset>,
  /// Optional filter returning only actual settlement rows when `Some(true)`.
  #[view(option, default(value = None))]
  filter_settlement_funding_rate: Option<bool>,
  /// Optional inclusive lower funding timestamp in Unix milliseconds.
  #[view(option, default(value = None))]
  filter_begin_time_inclusive: Option<TimestampMs>,
  /// Optional exclusive upper funding timestamp in Unix milliseconds.
  #[view(option, default(value = None))]
  filter_end_time_exclusive: Option<TimestampMs>,
}

impl HttpOperation for GetFundingRatePage {
  type Response = PageData<FundingRate>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.size == 0 {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "funding rate page size must be greater than zero",
      )));
    }
    let mut query = QueryBuilder::new();
    query.push_u64("contractId", self.contract_id.get());
    query.push_u64("size", u64::from(self.size));
    if let Some(ref offset) = self.offset_data {
      query.push_str("offsetData", offset.as_str());
    }
    if let Some(settlement_only) = self.filter_settlement_funding_rate {
      query.push_bool("filterSettlementFundingRate", settlement_only);
    }
    if let Some(start) = self.filter_begin_time_inclusive {
      query.push_i64("filterBeginTimeInclusive", start.as_millis());
    }
    if let Some(end) = self.filter_end_time_exclusive {
      query.push_i64("filterEndTimeExclusive", end.as_millis());
    }
    Ok(encode_public_get(utf8_from_string(
      query.finish("/api/v2/public/funding/getFundingRatePage"),
    )))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_edgex_response(status, body, codec)
  }
}
