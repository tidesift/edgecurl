//! Private order placement, cancellation, query, and fill history models (`/api/v2/private/order/*`).

#![allow(
  clippy::mutable_key_type,
  reason = "packvec::Utf8Bytes has immutable Eq/Ord/Hash; its internal UnsafeCell is layout-only"
)]

use std::collections::BTreeMap;

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use super::L2Signature;
use crate::{
  decimal::Decimal,
  enums::{
    CensorStatus, FillDirection, KlinePriceType, OrderSide, OrderStatus, OrderType, ResponseCode,
    TimeInForce,
  },
  ids::{
    AccountId, ClientOrderId, CoinId, ContractId, HexData, Nonce, OrderId, TimestampMs,
    TransactionId, UserId,
  },
};

/// Attached take-profit or stop-loss leg configuration (`openTp` / `openSl`) on
/// [`CreateOrderRequest`] and [`Order`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  default,
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OpenTpSl {
  /// Trigger price threshold.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  trigger_price: Option<Decimal>,
  /// Reference price source (`LAST_PRICE`, `MARK_PRICE`, `ORACLE_PRICE`, `INDEX_PRICE`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  trigger_price_type: Option<KlinePriceType>,
  /// Execution price (`"0"` for market TP/SL).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  price: Option<Decimal>,
  /// Optional size override for this TP/SL leg.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  size: Option<Decimal>,
}

/// Request payload for `POST /api/v2/private/order/createOrder` (requires EIP-712
/// `LimitOrderParams` signature).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(attrs(
    inline,
    allow(
      clippy::too_many_arguments,
      reason = "edgeX V2 createOrder wire payload has 14 required order and EIP-712 fields"
    )
  )),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CreateOrderRequest {
  /// Trading account ID.
  account_id: AccountId,
  /// Target perpetual contract ID.
  contract_id: ContractId,
  /// Order direction (`BUY` or `SELL`).
  side: OrderSide,
  /// Order quantity in base units.
  size: Decimal,
  /// Limit price (`"0"` for `MARKET`, `STOP_MARKET`, and `TAKE_PROFIT_MARKET`).
  price: Decimal,
  /// Client-defined idempotency order ID (also seeds deterministic `l2_nonce`).
  client_order_id: ClientOrderId,
  /// Order execution type (`LIMIT`, `MARKET`, `STOP_LIMIT`, `STOP_MARKET`, `TAKE_PROFIT_LIMIT`,
  /// `TAKE_PROFIT_MARKET`).
  #[cfg_attr(feature = "serde", serde(rename = "type"))]
  order_type: OrderType,
  /// Execution policy (`GOOD_TIL_CANCEL`, `IMMEDIATE_OR_CANCEL`, `FILL_OR_KILL`, `POST_ONLY`).
  time_in_force: TimeInForce,
  /// EIP-712 L2 nonce.
  l2_nonce: Nonce,
  /// Signed L2 order notional value.
  l2_value: Decimal,
  /// Signed L2 order base quantity.
  l2_size: Decimal,
  /// Signed L2 maximum fee amount (rounded up).
  l2_limit_fee: Decimal,
  /// EIP-712 expiration timestamp in Unix milliseconds.
  l2_expire_time: TimestampMs,
  /// EIP-712 L2 signature hex string.
  l2_signature: HexData,
  /// Restrict order to reducing an existing position.
  #[view(default(value = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  reduce_only: bool,
  /// Conditional trigger price (empty string `""` -> `None` on wire).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  trigger_price: Option<Decimal>,
  /// Reference price source for conditional orders.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  trigger_price_type: Option<KlinePriceType>,
  /// Order expiration timestamp in Unix milliseconds.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_ts_ms_empty_as_none"
    )
  )]
  expire_time: Option<TimestampMs>,
  /// Optional source key UUID.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  source_key: Option<Utf8Bytes>,
  /// Whether this is a position-level take-profit / stop-loss order.
  #[view(default(value = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  is_position_tpsl: bool,
  /// Parent order ID for attached TP/SL sub-orders.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  open_tpsl_parent_order_id: Option<OrderId>,
  /// Whether an attached take-profit leg (`open_tp`) is enabled.
  #[view(default(value = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  is_set_open_tp: bool,
  /// Attached take-profit leg parameters.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  open_tp: Option<OpenTpSl>,
  /// Whether an attached stop-loss leg (`open_sl`) is enabled.
  #[view(default(value = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  is_set_open_sl: bool,
  /// Attached stop-loss leg parameters.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  open_sl: Option<OpenTpSl>,
  /// Parent EIP-712 order hash for attached TP/SL sub-orders (`bytes32`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_hex_data_empty_as_none"
    )
  )]
  parent_order_hash: Option<HexData>,
  /// Sub-order index for attached TP/SL sub-orders (`0` for root orders).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_str_or_num"
    )
  )]
  sub_order_index: Option<u64>,
  /// Upstream extra metadata type tag.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  extra_type: Option<Utf8Bytes>,
  /// Upstream extra metadata JSON payload.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  extra_data_json: Option<Utf8Bytes>,
}

/// Acceptance payload returned by `POST /api/v2/private/order/createOrder`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CreateOrderResponse {
  /// Exchange-assigned snowflake order ID.
  order_id: OrderId,
}

/// Request payload for `POST /api/v2/private/order/cancelOrderById`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CancelOrderByIdRequest {
  /// Owning account identifier.
  account_id: AccountId,
  /// Exchange order IDs to cancel.
  #[view(get(const = false))]
  order_id_list: ThinVec<OrderId>,
}

/// Request payload for `POST /api/v2/private/order/cancelOrderByClientOrderId`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CancelOrderByClientOrderIdRequest {
  /// Owning account identifier.
  account_id: AccountId,
  /// Client order IDs to cancel.
  #[view(get(const = false))]
  client_order_id_list: ThinVec<ClientOrderId>,
}

/// Request payload for `POST /api/v2/private/order/cancelAllOrder`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CancelAllOrderRequest {
  /// Owning account identifier.
  account_id: AccountId,
  /// Optional collateral coin ID filter (empty = all coins).
  #[view(default(value = ThinVec::empty()), get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  filter_coin_id_list: ThinVec<CoinId>,
  /// Optional contract ID filter (empty = all contracts).
  #[view(default(value = ThinVec::empty()), get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  filter_contract_id_list: ThinVec<ContractId>,
  /// Optional order type filter (empty = all order types).
  #[view(default(value = ThinVec::empty()), get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  filter_order_type_list: ThinVec<OrderType>,
  /// Optional order status filter (empty = all active statuses).
  #[view(default(value = ThinVec::empty()), get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  filter_order_status_list: ThinVec<OrderStatus>,
  /// Optional position TP/SL filter (empty = all orders).
  #[view(default(value = ThinVec::empty()), get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  filter_is_position_tpsl: ThinVec<bool>,
}

/// Per-order cancellation outcome map returned by `cancelOrderById`, `cancelOrderByClientOrderId`,
/// and `cancelAllOrder`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CancelOrderResult {
  /// Map from order ID or client order ID to cancellation result code (`"SUCCESS"` or error code).
  #[cfg_attr(feature = "serde", serde(default))]
  cancel_result_map: BTreeMap<Utf8Bytes, ResponseCode>,
}

/// Request payload for `POST /api/v2/private/order/getMaxCreateOrderSize`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MaxCreateOrderSizeRequest {
  /// Owning account identifier.
  account_id: AccountId,
  /// Target contract identifier.
  contract_id: ContractId,
  /// Optional reference limit price for margin calculation.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  price: Option<Decimal>,
}

/// Maximum order sizing bounds returned by `POST /api/v2/private/order/getMaxCreateOrderSize`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MaxCreateOrderSize {
  /// Maximum buy order quantity in base units.
  max_buy_size: Decimal,
  /// Maximum sell order quantity in base units.
  max_sell_size: Decimal,
  /// Current best ask price used in the calculation.
  ask1_price: Decimal,
  /// Current best bid price used in the calculation.
  bid1_price: Decimal,
}

/// Active or historical order record returned by `getOrderById`, `getOrderByClientOrderId`,
/// `getActiveOrderPage`, `getHistoryOrderPage`, and private WebSocket `trade-event` updates.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Order {
  /// Exchange-assigned snowflake order ID.
  id: OrderId,
  /// Owning user ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  user_id: Option<UserId>,
  /// Owning account ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  account_id: Option<AccountId>,
  /// Collateral coin ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  coin_id: Option<CoinId>,
  /// Target contract ID.
  contract_id: ContractId,
  /// Order direction (`BUY` or `SELL`).
  side: OrderSide,
  /// Order limit price.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  price: Option<Decimal>,
  /// Original order quantity in base units.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  size: Option<Decimal>,
  /// Client-defined order identifier.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_order_id: Option<ClientOrderId>,
  /// Order execution type (`LIMIT`, `MARKET`, `STOP_MARKET`, etc.).
  #[cfg_attr(feature = "serde", serde(rename = "type"))]
  order_type: OrderType,
  /// Execution time-in-force policy.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  time_in_force: Option<TimeInForce>,
  /// Whether the order is reduce-only.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  reduce_only: Option<bool>,
  /// Conditional trigger price.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  trigger_price: Option<Decimal>,
  /// Trigger reference price type (`UNKNOWN_PRICE_TYPE` on non-conditional orders).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  trigger_price_type: Option<KlinePriceType>,
  /// Order expiration timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_ts_ms_empty_as_none"
    )
  )]
  expire_time: Option<TimestampMs>,
  /// Optional source key UUID.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  source_key: Option<Utf8Bytes>,
  /// Whether this is a position-level TP/SL order.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_position_tpsl: Option<bool>,
  /// Whether generated by liquidation.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_liquidate: Option<bool>,
  /// Whether generated by auto-deleveraging.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_deleverage: Option<bool>,
  /// Parent order ID if this is an attached TP/SL leg.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  open_tpsl_parent_order_id: Option<OrderId>,
  /// Whether an open take-profit leg was attached.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_set_open_tp: Option<bool>,
  /// Attached take-profit leg.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  open_tp: Option<OpenTpSl>,
  /// Whether an open stop-loss leg was attached.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_set_open_sl: Option<bool>,
  /// Attached stop-loss leg.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  open_sl: Option<OpenTpSl>,
  /// Whether settled without matching engine book crossing.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_without_match: Option<bool>,
  /// Size filled without book matching.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  without_match_fill_size: Option<Decimal>,
  /// Value filled without book matching.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  without_match_fill_value: Option<Decimal>,
  /// Peer account ID for non-matched settlement.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  without_match_peer_account_id: Option<AccountId>,
  /// Peer order ID for non-matched settlement.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  without_match_peer_order_id: Option<OrderId>,
  /// Effective maximum leverage for this order.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  max_leverage: Option<Decimal>,
  /// Applied taker fee rate.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  taker_fee_rate: Option<Decimal>,
  /// Applied maker fee rate.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  maker_fee_rate: Option<Decimal>,
  /// Applied liquidation fee rate.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  liquidate_fee_rate: Option<Decimal>,
  /// Protective worst price for market orders.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  market_limit_price: Option<Decimal>,
  /// Protective notional cap for market orders.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  market_limit_value: Option<Decimal>,
  /// Signed L2 nonce.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  l2_nonce: Option<Nonce>,
  /// Signed L2 order value.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  l2_value: Option<Decimal>,
  /// Signed L2 order size.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  l2_size: Option<Decimal>,
  /// Signed L2 fee limit.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  l2_limit_fee: Option<Decimal>,
  /// Signed L2 expiration timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_ts_ms_empty_as_none"
    )
  )]
  l2_expire_time: Option<TimestampMs>,
  /// Structured L2 signature components `(r, s, v)`.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  l2_signature: Option<L2Signature>,
  /// Upstream extra metadata type tag.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  extra_type: Option<Utf8Bytes>,
  /// Upstream extra metadata JSON blob.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  extra_data_json: Option<Utf8Bytes>,
  /// Current lifecycle status (`PENDING`, `OPEN`, `FILLED`, `CANCELED`, `UNTRIGGERED`, etc.).
  status: OrderStatus,
  /// Latest matching-engine sequence ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_str_or_num"
    )
  )]
  match_sequence_id: Option<u64>,
  /// Conditional activation timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_ts_ms_empty_as_none"
    )
  )]
  trigger_time: Option<TimestampMs>,
  /// Reference price observation timestamp at trigger time.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_ts_ms_empty_as_none"
    )
  )]
  trigger_price_time: Option<TimestampMs>,
  /// Observed reference price when triggered.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  trigger_price_value: Option<Decimal>,
  /// Cancellation reason code, if canceled.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  cancel_reason: Option<Utf8Bytes>,
  /// Cumulative filled base size.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_fill_size: Option<Decimal>,
  /// Cumulative filled quote value.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_fill_value: Option<Decimal>,
  /// Cumulative trading fees paid.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_fill_fee: Option<Decimal>,
  /// Highest fill execution price.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  max_fill_price: Option<Decimal>,
  /// Lowest fill execution price.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  min_fill_price: Option<Decimal>,
  /// Cumulative liquidation fee.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_liquidate_fee: Option<Decimal>,
  /// Cumulative realized PnL across fills of this order.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_realize_pnl: Option<Decimal>,
  /// Cumulative matched size (prior to final censoring).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_match_size: Option<Decimal>,
  /// Cumulative matched notional value.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_match_value: Option<Decimal>,
  /// Cumulative matched fee.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_match_fee: Option<Decimal>,
  /// Cumulative failed match size.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_fail_size: Option<Decimal>,
  /// Cumulative failed match value.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_fail_value: Option<Decimal>,
  /// Cumulative failed match fee.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_fail_fee: Option<Decimal>,
  /// Cumulative L2-approved fill size.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_approved_size: Option<Decimal>,
  /// Cumulative L2-approved fill value.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_approved_value: Option<Decimal>,
  /// Cumulative L2-approved fill fee.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_approved_fee: Option<Decimal>,
  /// Order creation timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_ts_ms_empty_as_none"
    )
  )]
  created_time: Option<TimestampMs>,
  /// Order last update timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_ts_ms_empty_as_none"
    )
  )]
  updated_time: Option<TimestampMs>,
}

/// Private order fill transaction returned by `getHistoryOrderFillTransactionPage` and private
/// WebSocket `trade-event` `orderFillTransaction` batches.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderFill {
  /// Fill transaction identifier.
  id: TransactionId,
  /// Owning user ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  user_id: Option<UserId>,
  /// Owning account ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  account_id: Option<AccountId>,
  /// Collateral coin ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  coin_id: Option<CoinId>,
  /// Contract ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  contract_id: Option<ContractId>,
  /// Exchange order ID that produced this fill.
  order_id: OrderId,
  /// Order direction (`orderSide` in V2 REST, `side` in SDK models).
  #[cfg_attr(
    feature = "serde",
    serde(default, alias = "side", skip_serializing_if = "Option::is_none")
  )]
  order_side: Option<OrderSide>,
  /// Executed base quantity.
  fill_size: Decimal,
  /// Executed quote notional value.
  fill_value: Decimal,
  /// Trading fee charged on this fill.
  fill_fee: Decimal,
  /// Execution price.
  fill_price: Decimal,
  /// Liquidation fee charged, if any.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  liquidate_fee: Option<Decimal>,
  /// Realized PnL from this fill.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  realize_pnl: Option<Decimal>,
  /// Liquidity role (`MAKER` or `TAKER`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  direction: Option<FillDirection>,
  /// Optional fill type tag (SDK model).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  fill_type: Option<Utf8Bytes>,
  /// Whether filled from a position TP/SL order.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_position_tpsl: Option<bool>,
  /// Whether part of a liquidation.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_liquidate: Option<bool>,
  /// Whether part of an auto-deleveraging event.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_deleverage: Option<bool>,
  /// Whether settled without book matching.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_without_match: Option<bool>,
  /// Matching-engine sequence ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_str_or_num"
    )
  )]
  match_sequence_id: Option<u64>,
  /// Fill index within the match batch.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  match_index: Option<u32>,
  /// Matching timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_ts_ms_empty_as_none"
    )
  )]
  match_time: Option<TimestampMs>,
  /// Counterparty account ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  match_account_id: Option<AccountId>,
  /// Counterparty order ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  match_order_id: Option<OrderId>,
  /// Unique match fill UUID.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  match_fill_id: Option<Utf8Bytes>,
  /// Linked position transaction ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  position_transaction_id: Option<TransactionId>,
  /// Linked collateral transaction ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  collateral_transaction_id: Option<TransactionId>,
  /// Upstream extra metadata type tag.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  extra_type: Option<Utf8Bytes>,
  /// Upstream extra metadata JSON blob.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  extra_data_json: Option<Utf8Bytes>,
  /// Censoring and L2 confirmation status.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  censor_status: Option<CensorStatus>,
  /// Censoring sequence number.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_str_or_num"
    )
  )]
  censor_tx_id: Option<u64>,
  /// Censoring timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_ts_ms_empty_as_none"
    )
  )]
  censor_time: Option<TimestampMs>,
  /// Censor failure code, if failed.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  censor_fail_code: Option<Utf8Bytes>,
  /// Censor failure reason, if failed.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  censor_fail_reason: Option<Utf8Bytes>,
  /// L2 batch transaction ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_str_or_num"
    )
  )]
  l2_tx_id: Option<u64>,
  /// L2 rejection timestamp.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_ts_ms_empty_as_none"
    )
  )]
  l2_reject_time: Option<TimestampMs>,
  /// L2 rejection error code.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  l2_reject_code: Option<Utf8Bytes>,
  /// L2 rejection reason.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  l2_reject_reason: Option<Utf8Bytes>,
  /// L2 approval timestamp.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_ts_ms_empty_as_none"
    )
  )]
  l2_approved_time: Option<TimestampMs>,
  /// Creation timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_ts_ms_empty_as_none"
    )
  )]
  created_time: Option<TimestampMs>,
  /// Last update timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_ts_ms_empty_as_none"
    )
  )]
  updated_time: Option<TimestampMs>,
}
