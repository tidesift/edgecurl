//! Private edgeX V2 order placement, cancellation, query, and fill history REST operations
//! (`/api/v2/private/order/*`).

use core::fmt::Write as _;
use std::string::String;

use edgecurl_types::{
  AccountId, ClientOrderId, OrderId, PageData, PageOffset, ThinVec, TimestampMs, Utf8Bytes,
  rest::private::order::{
    CancelAllOrderRequest, CancelOrderByClientOrderIdRequest, CancelOrderByIdRequest,
    CancelOrderResult, CreateOrderRequest, CreateOrderResponse, MaxCreateOrderSize,
    MaxCreateOrderSizeRequest, Order, OrderFill,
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

/// Places an EIP-712 signed order (`POST /api/v2/private/order/createOrder`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostCreateOrder {
  /// Signed order creation request payload.
  request: CreateOrderRequest,
}

impl HttpOperation for PostCreateOrder {
  type Response = CreateOrderResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if !self.request.size().is_positive() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "createOrder size must be strictly positive",
      )));
    }
    if self.request.client_order_id().as_str().is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "createOrder client_order_id must not be empty",
      )));
    }
    if !self.request.l2_signature().is_valid() {
      return Err(EncodeError::InvalidHexData(
        edgecurl_types::InvalidHexDataError::new(),
      ));
    }
    encode_private_post(
      EndpointHost::PerpsRest,
      "/api/v2/private/order/createOrder",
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

/// Cancels one or more open orders by exchange order ID
/// (`POST /api/v2/private/order/cancelOrderById`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostCancelOrderById {
  /// Cancel-by-ID request payload.
  request: CancelOrderByIdRequest,
}

impl HttpOperation for PostCancelOrderById {
  type Response = CancelOrderResult;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.request.order_id_list().is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "cancelOrderById order_id_list must not be empty",
      )));
    }
    encode_private_post(
      EndpointHost::PerpsRest,
      "/api/v2/private/order/cancelOrderById",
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
    decode_edgex_response(status, body, codec)
  }
}

/// Cancels one or more open orders by client order ID
/// (`POST /api/v2/private/order/cancelOrderByClientOrderId`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostCancelOrderByClientOrderId {
  /// Cancel-by-client-order-ID request payload.
  request: CancelOrderByClientOrderIdRequest,
}

impl HttpOperation for PostCancelOrderByClientOrderId {
  type Response = CancelOrderResult;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.request.client_order_id_list().is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "cancelOrderByClientOrderId client_order_id_list must not be empty",
      )));
    }
    encode_private_post(
      EndpointHost::PerpsRest,
      "/api/v2/private/order/cancelOrderByClientOrderId",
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
    decode_edgex_response(status, body, codec)
  }
}

/// Cancels all active orders matching optional coin/contract/type/status filters
/// (`POST /api/v2/private/order/cancelAllOrder`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostCancelAllOrder {
  /// Cancel-all request payload.
  request: CancelAllOrderRequest,
}

impl HttpOperation for PostCancelAllOrder {
  type Response = CancelOrderResult;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    encode_private_post(
      EndpointHost::PerpsRest,
      "/api/v2/private/order/cancelAllOrder",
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
    decode_edgex_response(status, body, codec)
  }
}

/// Queries maximum buy/sell order sizes for a contract at an optional limit price
/// (`POST /api/v2/private/order/getMaxCreateOrderSize`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostGetMaxCreateOrderSize {
  /// Max-order-size request payload.
  request: MaxCreateOrderSizeRequest,
}

impl HttpOperation for PostGetMaxCreateOrderSize {
  type Response = MaxCreateOrderSize;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    encode_private_post(
      EndpointHost::PerpsRest,
      "/api/v2/private/order/getMaxCreateOrderSize",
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
    decode_edgex_response(status, body, codec)
  }
}

/// Fetches cursor-paginated active open orders (`GET /api/v2/private/order/getActiveOrderPage`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetActiveOrderPage {
  /// Owning account ID.
  account_id: AccountId,
  /// Page size limit (must be greater than zero).
  size: u32,
  /// Optional cursor offset token.
  #[view(option, default(value = None))]
  offset_data: Option<PageOffset>,
}

impl HttpOperation for GetActiveOrderPage {
  type Response = PageData<Order>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.size == 0 {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "active order page size must be greater than zero",
      )));
    }
    let mut query = QueryBuilder::new();
    query.push_u64("accountId", self.account_id.get());
    query.push_u64("size", u64::from(self.size));
    if let Some(ref offset) = self.offset_data {
      query.push_str("offsetData", offset.as_str());
    }
    Ok(encode_private_get(utf8_from_string(
      query.finish("/api/v2/private/order/getActiveOrderPage"),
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

/// Fetches cursor-paginated historical orders (`GET /api/v2/private/order/getHistoryOrderPage`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetHistoryOrderPage {
  /// Owning account ID.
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

impl HttpOperation for GetHistoryOrderPage {
  type Response = PageData<Order>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.size == 0 {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "history order page size must be greater than zero",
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
    Ok(encode_private_get(utf8_from_string(
      query.finish("/api/v2/private/order/getHistoryOrderPage"),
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

/// Fetches cursor-paginated order fill executions
/// (`GET /api/v2/private/order/getHistoryOrderFillTransactionPage`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetHistoryOrderFillTransactionPage {
  /// Owning account ID.
  account_id: AccountId,
  /// Page size limit (must be greater than zero).
  size: u32,
  /// Optional cursor offset token.
  #[view(option, default(value = None))]
  offset_data: Option<PageOffset>,
}

impl HttpOperation for GetHistoryOrderFillTransactionPage {
  type Response = PageData<OrderFill>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.size == 0 {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "order fill page size must be greater than zero",
      )));
    }
    let mut query = QueryBuilder::new();
    query.push_u64("accountId", self.account_id.get());
    query.push_u64("size", u64::from(self.size));
    if let Some(ref offset) = self.offset_data {
      query.push_str("offsetData", offset.as_str());
    }
    Ok(encode_private_get(utf8_from_string(query.finish(
      "/api/v2/private/order/getHistoryOrderFillTransactionPage",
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

/// Fetches orders by exchange order ID list (`GET /api/v2/private/order/getOrderById`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetOrderById {
  /// Owning account ID.
  account_id: AccountId,
  /// Exchange order IDs to fetch (must be non-empty).
  #[view(get(const = false))]
  order_ids: ThinVec<OrderId>,
}

impl HttpOperation for GetOrderById {
  type Response = ThinVec<Order>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.order_ids.is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "order_ids must not be empty",
      )));
    }
    let mut joined = String::new();
    for (idx, oid) in self.order_ids.iter().enumerate() {
      if idx > 0 {
        joined.push(',');
      }
      let _ = write!(joined, "{}", oid.get());
    }
    let mut query = QueryBuilder::new();
    query.push_u64("accountId", self.account_id.get());
    query.push_str("orderIdList", &joined);
    Ok(encode_private_get(utf8_from_string(
      query.finish("/api/v2/private/order/getOrderById"),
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

/// Fetches orders by client order ID list (`GET /api/v2/private/order/getOrderByClientOrderId`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetOrderByClientOrderId {
  /// Owning account ID.
  account_id: AccountId,
  /// Client order IDs to fetch (must be non-empty).
  #[view(get(const = false))]
  client_order_ids: ThinVec<ClientOrderId>,
}

impl HttpOperation for GetOrderByClientOrderId {
  type Response = ThinVec<Order>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.client_order_ids.is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "client_order_ids must not be empty",
      )));
    }
    let mut joined = String::new();
    for (idx, cid) in self.client_order_ids.iter().enumerate() {
      if idx > 0 {
        joined.push(',');
      }
      joined.push_str(cid.as_str());
    }
    let mut query = QueryBuilder::new();
    query.push_u64("accountId", self.account_id.get());
    query.push_str("clientOrderIdList", &joined);
    Ok(encode_private_get(utf8_from_string(
      query.finish("/api/v2/private/order/getOrderByClientOrderId"),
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
