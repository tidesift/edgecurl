//! Private edgeX V2 inter-account transfer and L2 withdrawal REST operations
//! (`/api/v2/private/transfer/*` and `/api/v2/private/assets/*`).

use core::fmt::Write as _;
use std::string::String;

use edgecurl_types::{
  AccountId, CoinId, PageData, PageOffset, ThinVec, TransferId, Utf8Bytes,
  rest::private::transfer::{
    BatchTransferAvailableAmount, CreateTransferOutResponse, TransferAvailableAmount, TransferIn,
    TransferOut, TransferRequest, WithdrawRecord, WithdrawRequest,
  },
};
use tidecurl_utils::{JsonCodec, QueryBuilder, utf8_from_string};
use vitrina::View;

use crate::{
  error::{DecodeError, EncodeError},
  http::{
    account::{encode_private_get, encode_private_post},
    operation::{AuthRequirement, EncodedRequest, HttpOperation, decode_edgex_response},
  },
  network::EndpointHost,
};

fn join_u64s<I: IntoIterator<Item = u64>>(iter: I) -> String {
  let mut out = String::new();
  for (idx, val) in iter.into_iter().enumerate() {
    if idx > 0 {
      out.push(',');
    }
    let _ = write!(out, "{val}");
  }
  out
}

/// Submits an EIP-712 signed internal transfer (`POST /api/v2/private/transfer/createTransferOut`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostCreateTransferOut {
  /// Signed transfer-out request payload.
  request: TransferRequest,
}

impl HttpOperation for PostCreateTransferOut {
  type Response = CreateTransferOutResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if !self.request.amount().is_positive() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "createTransferOut amount must be strictly positive",
      )));
    }
    if self.request.account_id() == self.request.receiver_account_id() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "receiver_account_id must differ from account_id",
      )));
    }
    if !self.request.l2_signature().is_valid() {
      return Err(EncodeError::InvalidHexData(
        edgecurl_types::InvalidHexDataError::new(),
      ));
    }
    encode_private_post(
      EndpointHost::PerpsRest,
      "/api/v2/private/transfer/createTransferOut",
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
    decode_edgex_response(status, body, codec)
  }
}

/// Queries available balance for internal transfer-out
/// (`GET /api/v2/private/transfer/getTransferOutAvailableAmount`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetTransferOutAvailableAmount {
  /// Source account ID.
  account_id: AccountId,
  /// Collateral coin ID (`1000` for USDC).
  coin_id: CoinId,
}

impl HttpOperation for GetTransferOutAvailableAmount {
  type Response = TransferAvailableAmount;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut query = QueryBuilder::new();
    query.push_u64("accountId", self.account_id.get());
    query.push_u64("coinId", self.coin_id.get());
    Ok(encode_private_get(utf8_from_string(query.finish(
      "/api/v2/private/transfer/getTransferOutAvailableAmount",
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

/// Queries available transfer-out balances across multiple accounts
/// (`GET /api/v2/private/transfer/getBatchTransferOutAvailableAmount`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetBatchTransferOutAvailableAmount {
  /// Target account IDs (must be non-empty).
  #[view(get(const = false))]
  account_ids: ThinVec<AccountId>,
  /// Collateral coin ID.
  coin_id: CoinId,
}

impl HttpOperation for GetBatchTransferOutAvailableAmount {
  type Response = BatchTransferAvailableAmount;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.account_ids.is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "account_ids must not be empty",
      )));
    }
    let joined = join_u64s(self.account_ids.iter().map(|id| id.get()));
    let mut query = QueryBuilder::new();
    query.push_str("accountIdList", &joined);
    query.push_u64("coinId", self.coin_id.get());
    Ok(encode_private_get(utf8_from_string(query.finish(
      "/api/v2/private/transfer/getBatchTransferOutAvailableAmount",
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

/// Fetches incoming internal transfer records by IDs
/// (`GET /api/v2/private/transfer/getTransferInById`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetTransferInById {
  /// Recipient account ID.
  account_id: AccountId,
  /// Transfer-in record IDs (must be non-empty).
  #[view(get(const = false))]
  transfer_in_ids: ThinVec<TransferId>,
}

impl HttpOperation for GetTransferInById {
  type Response = ThinVec<TransferIn>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.transfer_in_ids.is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "transfer_in_ids must not be empty",
      )));
    }
    let joined = join_u64s(self.transfer_in_ids.iter().map(|id| id.get()));
    let mut query = QueryBuilder::new();
    query.push_u64("accountId", self.account_id.get());
    query.push_str("transferInIdList", &joined);
    Ok(encode_private_get(utf8_from_string(
      query.finish("/api/v2/private/transfer/getTransferInById"),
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

/// Fetches cursor-paginated incoming internal transfers
/// (`GET /api/v2/private/transfer/getTransferInPage`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetTransferInPage {
  /// Recipient account ID.
  account_id: AccountId,
  /// Page size limit (must be greater than zero).
  size: u32,
  /// Optional cursor offset token.
  #[view(option, default(value = None))]
  offset_data: Option<PageOffset>,
}

impl HttpOperation for GetTransferInPage {
  type Response = PageData<TransferIn>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.size == 0 {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "transfer-in page size must be greater than zero",
      )));
    }
    let mut query = QueryBuilder::new();
    query.push_u64("accountId", self.account_id.get());
    query.push_u64("size", u64::from(self.size));
    if let Some(ref offset) = self.offset_data {
      query.push_str("offsetData", offset.as_str());
    }
    Ok(encode_private_get(utf8_from_string(
      query.finish("/api/v2/private/transfer/getTransferInPage"),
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

/// Fetches outgoing internal transfer records by IDs
/// (`GET /api/v2/private/transfer/getTransferOutById`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetTransferOutById {
  /// Sender account ID.
  account_id: AccountId,
  /// Transfer-out record IDs (must be non-empty).
  #[view(get(const = false))]
  transfer_out_ids: ThinVec<TransferId>,
}

impl HttpOperation for GetTransferOutById {
  type Response = ThinVec<TransferOut>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.transfer_out_ids.is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "transfer_out_ids must not be empty",
      )));
    }
    let joined = join_u64s(self.transfer_out_ids.iter().map(|id| id.get()));
    let mut query = QueryBuilder::new();
    query.push_u64("accountId", self.account_id.get());
    query.push_str("transferOutIdList", &joined);
    Ok(encode_private_get(utf8_from_string(
      query.finish("/api/v2/private/transfer/getTransferOutById"),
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

/// Fetches cursor-paginated outgoing internal transfers
/// (`GET /api/v2/private/transfer/getTransferOutPage`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetTransferOutPage {
  /// Sender account ID.
  account_id: AccountId,
  /// Page size limit (must be greater than zero).
  size: u32,
  /// Optional cursor offset token.
  #[view(option, default(value = None))]
  offset_data: Option<PageOffset>,
}

impl HttpOperation for GetTransferOutPage {
  type Response = PageData<TransferOut>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.size == 0 {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "transfer-out page size must be greater than zero",
      )));
    }
    let mut query = QueryBuilder::new();
    query.push_u64("accountId", self.account_id.get());
    query.push_u64("size", u64::from(self.size));
    if let Some(ref offset) = self.offset_data {
      query.push_str("offsetData", offset.as_str());
    }
    Ok(encode_private_get(utf8_from_string(
      query.finish("/api/v2/private/transfer/getTransferOutPage"),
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

/// Queries available L2 withdrawal balance (`GET /api/v2/private/assets/getAvailableWithdrawAmount`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetAvailableWithdrawAmount {
  /// Source account ID.
  account_id: AccountId,
  /// Collateral coin ID (`1000` for USDC).
  coin_id: CoinId,
}

impl HttpOperation for GetAvailableWithdrawAmount {
  type Response = TransferAvailableAmount;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut query = QueryBuilder::new();
    query.push_u64("accountId", self.account_id.get());
    query.push_u64("coinId", self.coin_id.get());
    Ok(encode_private_get(utf8_from_string(query.finish(
      "/api/v2/private/assets/getAvailableWithdrawAmount",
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

fn validate_withdraw(req: &WithdrawRequest) -> Result<(), EncodeError> {
  if !req.amount().is_positive() {
    return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
      "withdrawal amount must be strictly positive",
    )));
  }
  if !req.eth_address().is_valid() {
    return Err(EncodeError::InvalidEvmAddress(
      edgecurl_types::InvalidEvmAddressError::new(),
    ));
  }
  if !req.l2_signature().is_valid() {
    return Err(EncodeError::InvalidHexData(
      edgecurl_types::InvalidHexDataError::new(),
    ));
  }
  Ok(())
}

macro_rules! withdraw_post_op {
  (
    $(#[$meta:meta])*
    $op:ident,
    path = $path:literal
  ) => {
    $(#[$meta])*
    #[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
    #[view(new(const, attrs(inline)), get(const, attrs(inline)))]
    pub struct $op {
      /// EIP-712 signed withdrawal request payload.
      request: WithdrawRequest,
    }

    impl HttpOperation for $op {
      type Response = WithdrawRecord;

      fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
        validate_withdraw(&self.request)?;
        encode_private_post(
          EndpointHost::PerpsRest,
          $path,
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
        decode_edgex_response(status, body, codec)
      }
    }
  };
}

withdraw_post_op!(
  /// Submits a normal L2 withdrawal (`POST /api/v2/private/assets/createNormalWithdraw`,
  /// requires EIP-712 `WithdrawalParams` signature).
  PostCreateNormalWithdraw,
  path = "/api/v2/private/assets/createNormalWithdraw"
);
withdraw_post_op!(
  /// Submits a fast L2 withdrawal (`POST /api/v2/private/assets/createFastWithdraw`,
  /// requires EIP-712 `WithdrawalParams` signature).
  PostCreateFastWithdraw,
  path = "/api/v2/private/assets/createFastWithdraw"
);
withdraw_post_op!(
  /// Submits a cross-chain withdrawal (`POST /api/v2/private/assets/createCrossWithdraw`,
  /// requires EIP-712 `WithdrawalParams` signature).
  PostCreateCrossWithdraw,
  path = "/api/v2/private/assets/createCrossWithdraw"
);
