//! Private edgeX V2 account, collateral, position, leverage, and margin-mode REST operations
//! (`/api/v2/private/account/*`).

use core::fmt::Write as _;
use std::string::String;

use edgecurl_types::{
  AccountId, CoinId, ContractId, PageData, PageOffset, ThinVec, TimestampMs, TransactionId,
  Utf8Bytes,
  rest::private::account::{
    AccountAsset, AccountAssetSnapshot, AccountInfo, Collateral, CollateralTransaction,
    DeleverageLight, Position, PositionOrderPage, PositionTerm, PositionTransaction,
    SetMarginModeRequest, UpdateLeverageRequest,
  },
};
use serde::Serialize;
use tidecurl_utils::{EncodedBody, HttpMethod, JsonCodec, QueryBuilder, utf8_from_string};
use vitrina::View;

use crate::{
  error::{DecodeError, EncodeError},
  http::operation::{
    AuthRequirement, EncodedRequest, HttpOperation, decode_edgex_response, decode_edgex_void,
  },
  network::EndpointHost,
};

pub(crate) fn encode_private_get(path_and_query: Utf8Bytes) -> EncodedRequest {
  EncodedRequest::new(
    EndpointHost::PerpsRest,
    HttpMethod::Get,
    path_and_query,
    EncodedBody::Empty,
    AuthRequirement::TransportHmac,
    1,
    true,
  )
}

pub(crate) fn encode_private_post<T: Serialize, C: JsonCodec>(
  host: EndpointHost,
  path: &'static str,
  payload: &T,
  auth: AuthRequirement,
  codec: &C,
) -> Result<EncodedRequest, EncodeError> {
  let bytes = codec.encode_vec(payload)?;
  Ok(EncodedRequest::new(
    host,
    HttpMethod::Post,
    Utf8Bytes::from_static(path),
    EncodedBody::Json(bytes),
    auth,
    1,
    false,
  ))
}

fn join_u64_list<I: IntoIterator<Item = u64>>(iter: I) -> String {
  let mut out = String::new();
  for (idx, val) in iter.into_iter().enumerate() {
    if idx > 0 {
      out.push(',');
    }
    let _ = write!(out, "{val}");
  }
  out
}

/// Fetches comprehensive account collateral, positions, valuation, and oracle prices
/// (`GET /api/v2/private/account/getAccountAsset`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetAccountAsset {
  /// Target account ID.
  account_id: AccountId,
}

impl HttpOperation for GetAccountAsset {
  type Response = AccountAsset;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut query = QueryBuilder::new();
    query.push_u64("accountId", self.account_id.get());
    Ok(encode_private_get(utf8_from_string(
      query.finish("/api/v2/private/account/getAccountAsset"),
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

/// Fetches cursor-paginated hourly/daily account equity snapshots
/// (`GET /api/v2/private/account/getAccountAssetSnapshotPage`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetAccountAssetSnapshotPage {
  /// Target account ID.
  account_id: AccountId,
  /// Page size limit (must be greater than zero).
  size: u32,
  /// Optional collateral coin ID filter.
  #[view(option, default(value = None))]
  coin_id: Option<CoinId>,
  /// Optional snapshot granularity tag (`0` = hourly, `1` = daily).
  #[view(option, default(value = None))]
  time_tag: Option<u32>,
  /// Optional cursor offset token.
  #[view(option, default(value = None))]
  offset_data: Option<PageOffset>,
}

impl HttpOperation for GetAccountAssetSnapshotPage {
  type Response = PageData<AccountAssetSnapshot>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.size == 0 {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "account snapshot page size must be greater than zero",
      )));
    }
    let mut query = QueryBuilder::new();
    query.push_u64("accountId", self.account_id.get());
    query.push_u64("size", u64::from(self.size));
    if let Some(coin) = self.coin_id {
      query.push_u64("coinId", coin.get());
    }
    if let Some(tag) = self.time_tag {
      query.push_u64("timeTag", u64::from(tag));
    }
    if let Some(ref offset) = self.offset_data {
      query.push_str("offsetData", offset.as_str());
    }
    Ok(encode_private_get(utf8_from_string(query.finish(
      "/api/v2/private/account/getAccountAssetSnapshotPage",
    ))))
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

/// Fetches account metadata and trade settings (`GET /api/v2/private/account/getAccountById`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetAccountById {
  /// Target account ID.
  account_id: AccountId,
}

impl HttpOperation for GetAccountById {
  type Response = AccountInfo;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut query = QueryBuilder::new();
    query.push_u64("accountId", self.account_id.get());
    Ok(encode_private_get(utf8_from_string(
      query.finish("/api/v2/private/account/getAccountById"),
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

/// Fetches auto-deleveraging (ADL) priority indicator lights
/// (`GET /api/v2/private/account/getAccountDeleverageLight`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetAccountDeleverageLight {
  /// Target account ID.
  account_id: AccountId,
}

impl HttpOperation for GetAccountDeleverageLight {
  type Response = DeleverageLight;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut query = QueryBuilder::new();
    query.push_u64("accountId", self.account_id.get());
    Ok(encode_private_get(utf8_from_string(query.finish(
      "/api/v2/private/account/getAccountDeleverageLight",
    ))))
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

/// Lists paginated sub-accounts under the authenticated user
/// (`GET /api/v2/private/account/getAccountPage`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetAccountPage {
  /// Page size limit (must be greater than zero).
  size: u32,
  /// Optional cursor offset token.
  #[view(option, default(value = None))]
  offset_data: Option<PageOffset>,
}

impl HttpOperation for GetAccountPage {
  type Response = PageData<AccountInfo>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.size == 0 {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "account page size must be greater than zero",
      )));
    }
    let mut query = QueryBuilder::new();
    query.push_u64("size", u64::from(self.size));
    if let Some(ref offset) = self.offset_data {
      query.push_str("offsetData", offset.as_str());
    }
    Ok(encode_private_get(utf8_from_string(
      query.finish("/api/v2/private/account/getAccountPage"),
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

/// Fetches collateral balances by coin IDs (`GET /api/v2/private/account/getCollateralByCoinId`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetCollateralByCoinId {
  /// Target account ID.
  account_id: AccountId,
  /// Collateral coin IDs to fetch (empty fetches all coins).
  #[view(get(const = false))]
  coin_ids: ThinVec<CoinId>,
}

impl HttpOperation for GetCollateralByCoinId {
  type Response = ThinVec<Collateral>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut query = QueryBuilder::new();
    query.push_u64("accountId", self.account_id.get());
    if !self.coin_ids.is_empty() {
      let joined = join_u64_list(self.coin_ids.iter().map(|c| c.get()));
      query.push_str("coinIdList", &joined);
    }
    Ok(encode_private_get(utf8_from_string(
      query.finish("/api/v2/private/account/getCollateralByCoinId"),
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

/// Fetches collateral transactions by IDs (`GET /api/v2/private/account/getCollateralTransactionById`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetCollateralTransactionById {
  /// Target account ID.
  account_id: AccountId,
  /// Collateral transaction IDs to fetch (must be non-empty).
  #[view(get(const = false))]
  transaction_ids: ThinVec<TransactionId>,
}

impl HttpOperation for GetCollateralTransactionById {
  type Response = ThinVec<CollateralTransaction>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.transaction_ids.is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "transaction_ids must not be empty",
      )));
    }
    let joined = join_u64_list(self.transaction_ids.iter().map(|id| id.get()));
    let mut query = QueryBuilder::new();
    query.push_u64("accountId", self.account_id.get());
    query.push_str("collateralTransactionIdList", &joined);
    Ok(encode_private_get(utf8_from_string(query.finish(
      "/api/v2/private/account/getCollateralTransactionById",
    ))))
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

/// Fetches cursor-paginated collateral ledger history
/// (`GET /api/v2/private/account/getCollateralTransactionPage`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetCollateralTransactionPage {
  /// Target account ID.
  account_id: AccountId,
  /// Page size limit (must be greater than zero).
  size: u32,
  /// Optional cursor offset token.
  #[view(option, default(value = None))]
  offset_data: Option<PageOffset>,
  /// Optional inclusive lower creation timestamp in Unix milliseconds.
  #[view(option, default(value = None))]
  filter_start_created_time_inclusive: Option<TimestampMs>,
  /// Optional exclusive upper creation timestamp in Unix milliseconds.
  #[view(option, default(value = None))]
  filter_end_created_time_exclusive: Option<TimestampMs>,
}

impl HttpOperation for GetCollateralTransactionPage {
  type Response = PageData<CollateralTransaction>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.size == 0 {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "collateral transaction page size must be greater than zero",
      )));
    }
    let mut query = QueryBuilder::new();
    query.push_u64("accountId", self.account_id.get());
    query.push_u64("size", u64::from(self.size));
    if let Some(ref offset) = self.offset_data {
      query.push_str("offsetData", offset.as_str());
    }
    if let Some(start) = self.filter_start_created_time_inclusive {
      query.push_i64("filterStartCreatedTimeInclusive", start.as_millis());
    }
    if let Some(end) = self.filter_end_created_time_exclusive {
      query.push_i64("filterEndCreatedTimeExclusive", end.as_millis());
    }
    Ok(encode_private_get(utf8_from_string(query.finish(
      "/api/v2/private/account/getCollateralTransactionPage",
    ))))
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

/// Fetches open positions by contract IDs (`GET /api/v2/private/account/getPositionByContractId`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetPositionByContractId {
  /// Target account ID.
  account_id: AccountId,
  /// Contract IDs to fetch (empty fetches all contracts).
  #[view(get(const = false))]
  contract_ids: ThinVec<ContractId>,
}

impl HttpOperation for GetPositionByContractId {
  type Response = ThinVec<Position>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut query = QueryBuilder::new();
    query.push_u64("accountId", self.account_id.get());
    if !self.contract_ids.is_empty() {
      let joined = join_u64_list(self.contract_ids.iter().map(|c| c.get()));
      query.push_str("contractIdList", &joined);
    }
    Ok(encode_private_get(utf8_from_string(
      query.finish("/api/v2/private/account/getPositionByContractId"),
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

/// Fetches numbered-page orders associated with a position
/// (`GET /api/v2/private/account/getPositionOrders`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  view = copy,
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetPositionOrders {
  /// Target account ID.
  account_id: AccountId,
  /// Target contract ID.
  contract_id: ContractId,
  /// 1-based page number.
  page: u32,
  /// Page size (`1..=100`).
  page_size: u32,
}

impl HttpOperation for GetPositionOrders {
  type Response = PositionOrderPage;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.page == 0 || self.page_size == 0 || self.page_size > 100 {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "getPositionOrders requires page >= 1 and 1 <= page_size <= 100",
      )));
    }
    let mut query = QueryBuilder::new();
    query.push_u64("accountId", self.account_id.get());
    query.push_u64("contractId", self.contract_id.get());
    query.push_u64("page", u64::from(self.page));
    query.push_u64("pageSize", u64::from(self.page_size));
    Ok(encode_private_get(utf8_from_string(
      query.finish("/api/v2/private/account/getPositionOrders"),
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

/// Fetches cursor-paginated closed/active position terms
/// (`GET /api/v2/private/account/getPositionTermPage`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetPositionTermPage {
  /// Target account ID.
  account_id: AccountId,
  /// Page size limit (must be greater than zero).
  size: u32,
  /// Optional cursor offset token.
  #[view(option, default(value = None))]
  offset_data: Option<PageOffset>,
}

impl HttpOperation for GetPositionTermPage {
  type Response = PageData<PositionTerm>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.size == 0 {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "position term page size must be greater than zero",
      )));
    }
    let mut query = QueryBuilder::new();
    query.push_u64("accountId", self.account_id.get());
    query.push_u64("size", u64::from(self.size));
    if let Some(ref offset) = self.offset_data {
      query.push_str("offsetData", offset.as_str());
    }
    Ok(encode_private_get(utf8_from_string(
      query.finish("/api/v2/private/account/getPositionTermPage"),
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

/// Fetches position transactions by IDs (`GET /api/v2/private/account/getPositionTransactionById`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetPositionTransactionById {
  /// Target account ID.
  account_id: AccountId,
  /// Position transaction IDs to fetch (must be non-empty).
  #[view(get(const = false))]
  transaction_ids: ThinVec<TransactionId>,
}

impl HttpOperation for GetPositionTransactionById {
  type Response = ThinVec<PositionTransaction>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.transaction_ids.is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "transaction_ids must not be empty",
      )));
    }
    let joined = join_u64_list(self.transaction_ids.iter().map(|id| id.get()));
    let mut query = QueryBuilder::new();
    query.push_u64("accountId", self.account_id.get());
    query.push_str("positionTransactionIdList", &joined);
    Ok(encode_private_get(utf8_from_string(query.finish(
      "/api/v2/private/account/getPositionTransactionById",
    ))))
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

/// Fetches cursor-paginated position ledger history
/// (`GET /api/v2/private/account/getPositionTransactionPage`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetPositionTransactionPage {
  /// Target account ID.
  account_id: AccountId,
  /// Page size limit (must be greater than zero).
  size: u32,
  /// Optional cursor offset token.
  #[view(option, default(value = None))]
  offset_data: Option<PageOffset>,
}

impl HttpOperation for GetPositionTransactionPage {
  type Response = PageData<PositionTransaction>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.size == 0 {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "position transaction page size must be greater than zero",
      )));
    }
    let mut query = QueryBuilder::new();
    query.push_u64("accountId", self.account_id.get());
    query.push_u64("size", u64::from(self.size));
    if let Some(ref offset) = self.offset_data {
      query.push_str("offsetData", offset.as_str());
    }
    Ok(encode_private_get(utf8_from_string(query.finish(
      "/api/v2/private/account/getPositionTransactionPage",
    ))))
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

/// Updates account-wide or per-contract leverage (`POST /api/v2/private/account/updateLeverageSetting`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostUpdateLeverageSetting {
  /// Leverage update request payload.
  request: UpdateLeverageRequest,
}

impl HttpOperation for PostUpdateLeverageSetting {
  type Response = ();

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if !self.request.leverage().is_positive() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "leverage must be strictly positive",
      )));
    }
    encode_private_post(
      EndpointHost::PerpsRest,
      "/api/v2/private/account/updateLeverageSetting",
      &self.request,
      AuthRequirement::TransportHmac,
      codec,
    )
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_edgex_void(status, body, codec)
  }
}

/// Switches per-contract cross/isolated margin mode (`POST /api/v2/private/account/setMarginMode`,
/// requires EIP-712 `SetMarginPreferenceParams` signature).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostSetMarginMode {
  /// EIP-712 signed margin mode request payload.
  request: SetMarginModeRequest,
}

impl HttpOperation for PostSetMarginMode {
  type Response = ();

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if !self.request.signer().is_valid() {
      return Err(EncodeError::InvalidEvmAddress(
        edgecurl_types::InvalidEvmAddressError::new(),
      ));
    }
    if !self.request.l2_signature().is_valid() {
      return Err(EncodeError::InvalidHexData(
        edgecurl_types::InvalidHexDataError::new(),
      ));
    }
    encode_private_post(
      EndpointHost::PerpsRest,
      "/api/v2/private/account/setMarginMode",
      &self.request,
      AuthRequirement::TransportHmacAndL2Eip712,
      codec,
    )
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_edgex_void(status, body, codec)
  }
}
