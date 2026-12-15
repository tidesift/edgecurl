//! Private account, collateral, position, leverage, margin-mode, and ledger history models
//! (`/api/v2/private/account/*`).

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
    AccountStatus, CensorStatus, CollateralTransactionType, KlinePriceType, MarginMode, OrderSide,
    OrderStatus, OrderType, PositionTransactionType, TimeInForce, TransferReason,
  },
  ids::{
    AccountId, ClientOrderId, CoinId, ContractId, EvmAddress, HexData, Nonce, OrderId, TimestampMs,
    TransactionId, TransferId, UserId,
  },
};

/// Per-account or per-contract fee and leverage configuration (`defaultTradeSetting` /
/// `contractIdToTradeSetting`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TradeSetting {
  /// Optional contract ID when emitted in SDK-normalized settings.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  contract_id: Option<ContractId>,
  /// Whether custom maker/taker fee rates are active.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_set_fee_rate: Option<bool>,
  /// Custom taker fee rate (`""` -> `None` when unset).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  taker_fee_rate: Option<Decimal>,
  /// Custom maker fee rate (`""` -> `None` when unset).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  maker_fee_rate: Option<Decimal>,
  /// Whether fee discount overrides are active.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_set_fee_discount: Option<bool>,
  /// Taker fee discount multiplier (`""` -> `None` when unset).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  taker_fee_discount: Option<Decimal>,
  /// Maker fee discount multiplier (`""` -> `None` when unset).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  maker_fee_discount: Option<Decimal>,
  /// Whether a custom maximum leverage override is active.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_set_max_leverage: Option<bool>,
  /// Configured maximum leverage (`""` -> `None` when unset).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  max_leverage: Option<Decimal>,
  /// Configured active leverage multiplier, if provided.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  leverage: Option<Decimal>,
  /// Configured margin mode, if provided.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  margin_mode: Option<MarginMode>,
  /// Configured position mode string, if provided.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  position_mode: Option<Utf8Bytes>,
  /// Setting creation timestamp in Unix milliseconds, if provided.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_ts_ms_empty_as_none"
    )
  )]
  created_time: Option<TimestampMs>,
  /// Setting last update timestamp in Unix milliseconds, if provided.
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

/// Account metadata and trading configuration returned by `getAccountById`, `getAccountPage`,
/// `getAccountAsset`, and private WebSocket `Snapshot` pushes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AccountInfo {
  /// Unique account identifier.
  id: AccountId,
  /// Owning user identifier.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  user_id: Option<UserId>,
  /// Primary wallet EVM address.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_evm_address_empty_as_none"
    )
  )]
  eth_address: Option<EvmAddress>,
  /// External linked EVM address, if present.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_evm_address_empty_as_none"
    )
  )]
  external_address: Option<EvmAddress>,
  /// Account display name, if present.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  account_name: Option<Utf8Bytes>,
  /// Legacy L2 public key X coordinate, if present.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_hex_data_empty_as_none"
    )
  )]
  l2_key: Option<HexData>,
  /// Legacy L2 public key Y coordinate, if present.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_hex_data_empty_as_none"
    )
  )]
  l2_key_y_coordinate: Option<HexData>,
  /// Client-facing account label (for example, `"main"`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_account_id: Option<Utf8Bytes>,
  /// Whether this is a protocol system account.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_system_account: Option<bool>,
  /// Delegated EIP-712 trading signer addresses authorized for this account.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  signers: Option<ThinVec<EvmAddress>>,
  /// Permission bitmasks keyed by signer address.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  signer_permissions: Option<BTreeMap<Utf8Bytes, HexData>>,
  /// Account-wide default fee and leverage settings.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  default_trade_setting: Option<TradeSetting>,
  /// Per-contract fee and leverage overrides keyed by [`ContractId`].
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  contract_id_to_trade_setting: Option<BTreeMap<ContractId, TradeSetting>>,
  /// Per-contract margin mode overrides keyed by [`ContractId`].
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  contract_id_to_margin_mode: Option<BTreeMap<ContractId, MarginMode>>,
  /// Account-level maximum leverage cap (`"0"` = unlimited / default).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  max_leverage_limit: Option<Decimal>,
  /// Custom per-minute order creation rate limit (`0` = default tier).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  create_order_per_minute_limit: Option<u32>,
  /// Optional artificial order entry delay in milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  create_order_delay_millis: Option<u64>,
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
  /// Account lifecycle status (`NORMAL`, `CENSORING`, `DISABLED`, etc.).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  status: Option<AccountStatus>,
  /// Whether the account is currently undergoing liquidation.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_liquidating: Option<bool>,
  /// Account creation timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_ts_ms_empty_as_none"
    )
  )]
  created_time: Option<TimestampMs>,
  /// Account last update timestamp in Unix milliseconds.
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

/// Collateral balance and cumulative cash-flow counters returned by `getCollateralByCoinId`,
/// `getAccountAsset`, and private WebSocket `trade-event` updates.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Collateral {
  /// Owning user identifier (omitted on compact WS deltas).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  user_id: Option<UserId>,
  /// Owning account identifier (omitted on compact WS deltas).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  account_id: Option<AccountId>,
  /// Collateral coin identifier (for example, `"1000"` for USDC).
  coin_id: CoinId,
  /// Current net collateral balance (may be negative when open positions have unrealized value).
  amount: Decimal,
  /// Legacy accounting balance, if present.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  legacy_amount: Option<Decimal>,
  /// Cumulative deposits in this collateral coin.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_deposit_amount: Option<Decimal>,
  /// Cumulative withdrawals in this collateral coin.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_withdraw_amount: Option<Decimal>,
  /// Cumulative internal transfers received.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_transfer_in_amount: Option<Decimal>,
  /// Cumulative internal transfers sent.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_transfer_out_amount: Option<Decimal>,
  /// Cumulative notional paid for position buys.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_position_buy_amount: Option<Decimal>,
  /// Cumulative notional received for position sells.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_position_sell_amount: Option<Decimal>,
  /// Cumulative trading fees paid.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_fill_fee_amount: Option<Decimal>,
  /// Cumulative funding fees paid / received.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_funding_fee_amount: Option<Decimal>,
  /// Cumulative fee rebate / income received.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_fill_fee_income_amount: Option<Decimal>,
  /// Record creation timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_ts_ms_empty_as_none"
    )
  )]
  created_time: Option<TimestampMs>,
  /// Record last update timestamp in Unix milliseconds.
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

/// Cumulative position volume, fee, and PnL counters nested inside [`Position`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PositionStat {
  /// Cumulative opened size.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_open_size: Option<Decimal>,
  /// Cumulative opened notional value.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_open_value: Option<Decimal>,
  /// Cumulative opening fees.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_open_fee: Option<Decimal>,
  /// Cumulative closed size.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_close_size: Option<Decimal>,
  /// Cumulative closed notional value.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_close_value: Option<Decimal>,
  /// Cumulative closing fees.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_close_fee: Option<Decimal>,
  /// Cumulative funding fees.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_funding_fee: Option<Decimal>,
  /// Cumulative liquidation fees.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_liquidate_fee: Option<Decimal>,
  /// Cumulative realized PnL, if provided.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_realize_pnl: Option<Decimal>,
  /// Cumulative auto-deleveraged size, if provided.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cum_deleverage_size: Option<Decimal>,
}

/// Perpetual contract position returned by `getPositionByContractId`, `getAccountAsset`, and
/// private WebSocket `trade-event` updates.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Position {
  /// Owning user identifier.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  user_id: Option<UserId>,
  /// Owning account identifier.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  account_id: Option<AccountId>,
  /// Collateral coin identifier.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  coin_id: Option<CoinId>,
  /// Contract identifier.
  contract_id: ContractId,
  /// Current signed open position size (positive = long, negative = short).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  open_size: Option<Decimal>,
  /// Current signed open position notional value.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  open_value: Option<Decimal>,
  /// Cumulative open fees on the active position term.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  open_fee: Option<Decimal>,
  /// Accrued funding fee on the active position term.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  funding_fee: Option<Decimal>,
  /// Optional SDK-normalized position size field.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  size: Option<Decimal>,
  /// Optional SDK-normalized position entry price field.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  price: Option<Decimal>,
  /// Number of historical long position terms.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  long_term_count: Option<u32>,
  /// Current long term statistics.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  long_term_stat: Option<PositionStat>,
  /// Current long term creation timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_ts_ms_empty_as_none"
    )
  )]
  long_term_created_time: Option<TimestampMs>,
  /// Current long term update timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_ts_ms_empty_as_none"
    )
  )]
  long_term_updated_time: Option<TimestampMs>,
  /// Number of historical short position terms.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  short_term_count: Option<u32>,
  /// Current short term statistics.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  short_term_stat: Option<PositionStat>,
  /// Current short term creation timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_ts_ms_empty_as_none"
    )
  )]
  short_term_created_time: Option<TimestampMs>,
  /// Current short term update timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_ts_ms_empty_as_none"
    )
  )]
  short_term_updated_time: Option<TimestampMs>,
  /// Lifetime cumulative long position statistics.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  long_total_stat: Option<PositionStat>,
  /// Lifetime cumulative short position statistics.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  short_total_stat: Option<PositionStat>,
  /// Active margin mode (`0` = cross, `1` = isolated), when present.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  margin_mode: Option<MarginMode>,
  /// Allocated isolated margin, when in isolated mode.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  isolated_margin: Option<Decimal>,
  /// Manually adjusted isolated margin delta, if present.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  adjusted_margin: Option<Decimal>,
  /// Whether this position is currently being liquidated.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_liquidating: Option<bool>,
  /// Position record creation timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_ts_ms_empty_as_none"
    )
  )]
  created_time: Option<TimestampMs>,
  /// Position record last update timestamp in Unix milliseconds.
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

/// Risk, liquidation, and PnL valuation for a single open position inside [`AccountAsset`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PositionAsset {
  /// Owning user identifier.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  user_id: Option<UserId>,
  /// Owning account identifier.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  account_id: Option<AccountId>,
  /// Collateral coin identifier.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  coin_id: Option<CoinId>,
  /// Contract identifier.
  contract_id: ContractId,
  /// Mark-to-market position notional value.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  position_value: Option<Decimal>,
  /// Effective maximum leverage.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  max_leverage: Option<Decimal>,
  /// Initial margin requirement (`initialMarginRequirement` / `initialMargin`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      alias = "initialMargin",
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  initial_margin_requirement: Option<Decimal>,
  /// Maintenance margin requirement, if provided.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  maintenance_margin: Option<Decimal>,
  /// Risk tier maintenance rate.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  risk_rate: Option<Decimal>,
  /// Maintenance risk notional value.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  risk_value: Option<Decimal>,
  /// Volume-weighted average entry price.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  avg_entry_price: Option<Decimal>,
  /// Estimated liquidation price (`liquidatePrice` / `liquidationPrice`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      alias = "liquidationPrice",
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  liquidate_price: Option<Decimal>,
  /// Estimated bankruptcy price (`bankruptPrice` / `bankruptcyPrice`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      alias = "bankruptcyPrice",
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  bankrupt_price: Option<Decimal>,
  /// Worst-case close price.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  worst_close_price: Option<Decimal>,
  /// Unrealized PnL (`unrealizePnl` / `unrealizedPnl`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      alias = "unrealizedPnl",
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  unrealize_pnl: Option<Decimal>,
  /// Realized PnL for the active term (`termRealizePnl` / `realizedPnl`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      alias = "realizedPnl",
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  term_realize_pnl: Option<Decimal>,
  /// Cumulative lifetime realized PnL on this contract.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  total_realize_pnl: Option<Decimal>,
  /// Open order notional value on this contract, if provided.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  open_order_value: Option<Decimal>,
  /// Notional value, if provided.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  notional_value: Option<Decimal>,
  /// Maximum withdrawable collateral attributable to this position, if provided.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  max_withdrawable_amount: Option<Decimal>,
}

/// Account-level collateral equity and margin summary inside [`AccountAsset`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CollateralAsset {
  /// Owning user identifier.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  user_id: Option<UserId>,
  /// Owning account identifier.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  account_id: Option<AccountId>,
  /// Collateral coin identifier.
  coin_id: CoinId,
  /// Total account equity in this collateral coin.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  total_equity: Option<Decimal>,
  /// Sum of absolute open position notional values.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  total_position_value_abs: Option<Decimal>,
  /// Aggregate initial margin requirement (`initialMarginRequirement` / `initialMargin`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      alias = "initialMargin",
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  initial_margin_requirement: Option<Decimal>,
  /// Aggregate maintenance risk value.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  risk_value: Option<Decimal>,
  /// Collateral locked in pending withdrawals.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  pending_withdraw_amount: Option<Decimal>,
  /// Collateral locked in pending outgoing transfers.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  pending_transfer_out_amount: Option<Decimal>,
  /// Collateral reserved by open resting orders.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  order_frozen_amount: Option<Decimal>,
  /// Available free collateral (`availableAmount` / `availableBalance`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      alias = "availableBalance",
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  available_amount: Option<Decimal>,
  /// Wallet balance, if provided.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  wallet_balance: Option<Decimal>,
  /// Maintenance margin, if provided.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  maintenance_margin: Option<Decimal>,
  /// Order margin, if provided.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  order_margin: Option<Decimal>,
  /// Position margin, if provided.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  position_margin: Option<Decimal>,
  /// Total unrealized PnL, if provided.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  unrealized_pnl: Option<Decimal>,
  /// Cross-margin unrealized PnL, if provided.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  crossed_unrealized_pnl: Option<Decimal>,
  /// Isolated-margin unrealized PnL, if provided.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  isolated_unrealized_pnl: Option<Decimal>,
  /// Maximum withdrawable amount, if provided.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  max_withdrawable_amount: Option<Decimal>,
}

/// Signed oracle price attestation inside [`IndexPrice::oracle_price_signature`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OraclePriceSignature {
  /// Contract identifier.
  contract_id: ContractId,
  /// Oracle signer identifier / address.
  #[view(get(const = false))]
  signer: Utf8Bytes,
  /// Signed oracle price.
  price: Decimal,
  /// External oracle asset identifier.
  #[view(get(const = false))]
  external_asset_id: Utf8Bytes,
  /// Signature components `(r, s, v)`.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  signature: Option<L2Signature>,
  /// Attestation timestamp in Unix milliseconds.
  timestamp: TimestampMs,
}

/// Oracle or mark price entry inside [`AccountAsset`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct IndexPrice {
  /// Contract identifier.
  contract_id: ContractId,
  /// Price series type (`ORACLE_PRICE`, `INDEX_PRICE`, `MARK_PRICE`, etc.).
  price_type: KlinePriceType,
  /// Observed price value.
  price_value: Decimal,
  /// Observation timestamp in Unix milliseconds.
  created_time: TimestampMs,
  /// Supporting oracle signatures, if included.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  oracle_price_signature: ThinVec<OraclePriceSignature>,
}

/// Comprehensive account state returned by `GET /api/v2/private/account/getAccountAsset`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AccountAsset {
  /// Account metadata and trading settings.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  account: Option<AccountInfo>,
  /// Raw collateral balance records.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  collateral_list: ThinVec<Collateral>,
  /// Open perpetual positions.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  position_list: ThinVec<Position>,
  /// Monotonic account state version (quoted string on wire).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_str_or_num"
    )
  )]
  version: Option<u64>,
  /// Per-position valuation and risk metrics.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  position_asset_list: ThinVec<PositionAsset>,
  /// Per-collateral equity and margin summaries.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  collateral_asset_model_list: ThinVec<CollateralAsset>,
  /// Reference oracle prices used for valuation.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  oracle_price_list: ThinVec<IndexPrice>,
  /// Reference mark prices used for valuation, if present.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  mark_price_list: ThinVec<IndexPrice>,
}

/// Hourly or daily account equity snapshot returned by `getAccountAssetSnapshotPage`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AccountAssetSnapshot {
  /// Owning user identifier.
  user_id: UserId,
  /// Owning account identifier.
  account_id: AccountId,
  /// Collateral coin identifier.
  coin_id: CoinId,
  /// Snapshot granularity tag (`0` = hourly, `1` = daily).
  time_tag: u32,
  /// Snapshot timestamp in Unix milliseconds.
  snapshot_time: TimestampMs,
  /// Total account equity at `snapshot_time`.
  total_equity: Decimal,
  /// Term realized PnL at `snapshot_time`.
  term_realize_pnl: Decimal,
  /// Unrealized PnL at `snapshot_time`.
  unrealize_pnl: Decimal,
  /// Cumulative realized PnL at `snapshot_time`.
  total_realize_pnl: Decimal,
}

/// Auto-deleveraging (ADL) indicator lights returned by `getAccountDeleverageLight`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct DeleverageLight {
  /// Map from [`ContractId`] to ADL priority light count (`0..=5`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  position_contract_id_to_light_number_map: Option<BTreeMap<ContractId, u32>>,
  /// Optional scalar deleverage level indicator.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  deleverage_level: Option<Utf8Bytes>,
}

/// Historical position term record returned by `getPositionTermPage`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PositionTerm {
  /// Owning user identifier.
  user_id: UserId,
  /// Owning account identifier.
  account_id: AccountId,
  /// Collateral coin identifier.
  coin_id: CoinId,
  /// Contract identifier.
  contract_id: ContractId,
  /// Sequential term counter for this contract (`1`, `2`, ...).
  term_count: u32,
  /// Cumulative opened size during this term.
  cum_open_size: Decimal,
  /// Cumulative opened value during this term.
  cum_open_value: Decimal,
  /// Cumulative opening fees during this term.
  cum_open_fee: Decimal,
  /// Cumulative closed size during this term.
  cum_close_size: Decimal,
  /// Cumulative closed value during this term.
  cum_close_value: Decimal,
  /// Cumulative closing fees during this term.
  cum_close_fee: Decimal,
  /// Cumulative funding fees during this term.
  cum_funding_fee: Decimal,
  /// Cumulative liquidation fees during this term.
  cum_liquidate_fee: Decimal,
  /// Term creation timestamp in Unix milliseconds.
  created_time: TimestampMs,
  /// Term last update timestamp in Unix milliseconds.
  updated_time: TimestampMs,
  /// Active leverage at the close/snapshot of this term.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  current_leverage: Option<Decimal>,
}

/// Order record returned inside `GET /api/v2/private/account/getPositionOrders`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PositionOrder {
  /// Exchange order ID.
  id: OrderId,
  /// Owning user ID.
  user_id: UserId,
  /// Owning account ID.
  account_id: AccountId,
  /// Collateral coin ID.
  coin_id: CoinId,
  /// Contract ID.
  contract_id: ContractId,
  /// Order execution type (`LIMIT`, `MARKET`, etc.).
  #[cfg_attr(feature = "serde", serde(rename = "type"))]
  order_type: OrderType,
  /// Order side (`BUY` or `SELL`).
  side: OrderSide,
  /// Order price.
  price: Decimal,
  /// Original order size.
  size: Decimal,
  /// Remaining unfilled size.
  unfill_size: Decimal,
  /// Executed size.
  executed_size: Decimal,
  /// Executed notional value.
  executed_value: Decimal,
  /// Total fee paid on execution.
  executed_fee: Decimal,
  /// Average execution price.
  executed_avg_price: Decimal,
  /// Final or current order status.
  status: OrderStatus,
  /// Time-in-force policy (accepts short `"GTC"` and canonical `"GOOD_TIL_CANCEL"`).
  time_in_force: TimeInForce,
  /// Order expiration timestamp in Unix milliseconds.
  expire_time: TimestampMs,
  /// Client-assigned order ID.
  client_order_id: ClientOrderId,
  /// Whether this order is reduce-only.
  reduce_only: bool,
  /// Whether this order is post-only.
  post_only: bool,
  /// Whether this order is hidden.
  hidden: bool,
  /// Creation timestamp in Unix milliseconds.
  created_time: TimestampMs,
  /// Last update timestamp in Unix milliseconds.
  updated_time: TimestampMs,
}

/// Numbered page returned by `GET /api/v2/private/account/getPositionOrders`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PositionOrderPage {
  /// 1-based current page index.
  page: u32,
  /// Requested page size (`1..=100`).
  page_size: u32,
  /// Total matching orders across all pages.
  total: u64,
  /// Orders on this page.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  order_list: ThinVec<PositionOrder>,
}

/// Position ledger movement returned by `getPositionTransactionPage` / `getPositionTransactionById`
/// and private WebSocket `trade-event`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PositionTransaction {
  /// Transaction identifier.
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
  /// Position transaction category.
  #[cfg_attr(feature = "serde", serde(rename = "type"))]
  tx_type: PositionTransactionType,
  /// Change in open position size.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  delta_open_size: Option<Decimal>,
  /// Change in open position value.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  delta_open_value: Option<Decimal>,
  /// Change in open fee.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  delta_open_fee: Option<Decimal>,
  /// Change in funding fee.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  delta_funding_fee: Option<Decimal>,
  /// Open size before this movement.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  before_open_size: Option<Decimal>,
  /// Open value before this movement.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  before_open_value: Option<Decimal>,
  /// Open fee before this movement.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  before_open_fee: Option<Decimal>,
  /// Funding fee before this movement.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  before_funding_fee: Option<Decimal>,
  /// Closed portion size.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  fill_close_size: Option<Decimal>,
  /// Closed portion notional value.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  fill_close_value: Option<Decimal>,
  /// Closed portion fee.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  fill_close_fee: Option<Decimal>,
  /// Opened portion size.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  fill_open_size: Option<Decimal>,
  /// Opened portion notional value.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  fill_open_value: Option<Decimal>,
  /// Opened portion fee.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  fill_open_fee: Option<Decimal>,
  /// Fill execution price.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  fill_price: Option<Decimal>,
  /// Liquidation fee charged.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  liquidate_fee: Option<Decimal>,
  /// Realized PnL from this movement.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  realize_pnl: Option<Decimal>,
  /// Whether this movement was a liquidation.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_liquidate: Option<bool>,
  /// Whether this movement was an auto-deleveraging event.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_deleverage: Option<bool>,
  /// Funding settlement timestamp (`"0"` when not a funding movement).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_ts_ms_empty_as_none"
    )
  )]
  funding_time: Option<TimestampMs>,
  /// Applied funding rate (`""` -> `None` when not a funding movement).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  funding_rate: Option<Decimal>,
  /// Index price used for funding settlement.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  funding_index_price: Option<Decimal>,
  /// Oracle price used for funding settlement.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  funding_oracle_price: Option<Decimal>,
  /// Position size at funding settlement.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  funding_position_size: Option<Decimal>,
  /// Related order ID (`"0"` when not order-driven).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  order_id: Option<OrderId>,
  /// Related order fill transaction ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  order_fill_transaction_id: Option<TransactionId>,
  /// Related collateral transaction ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  collateral_transaction_id: Option<TransactionId>,
  /// Related forced trade ID (`"0"` when unused).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  force_trade_id: Option<TransactionId>,
  /// Optional upstream metadata type.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  extra_type: Option<Utf8Bytes>,
  /// Optional upstream metadata JSON.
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
  /// L2 rejection timestamp (`"0"` if not rejected).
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
  /// L2 approval timestamp (`"0"` if pending).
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

/// Collateral ledger movement returned by `getCollateralTransactionPage`,
/// `getCollateralTransactionById`, and private WebSocket `trade-event`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CollateralTransaction {
  /// Transaction identifier.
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
  /// Collateral transaction category.
  #[cfg_attr(feature = "serde", serde(rename = "type"))]
  tx_type: CollateralTransactionType,
  /// Collateral balance change delta.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  delta_amount: Option<Decimal>,
  /// Legacy collateral balance delta.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  delta_legacy_amount: Option<Decimal>,
  /// Collateral balance immediately prior to this transaction.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  before_amount: Option<Decimal>,
  /// Legacy collateral balance immediately prior to this transaction.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  before_legacy_amount: Option<Decimal>,
  /// Associated closing size (`""` -> `None` on deposits/transfers).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  fill_close_size: Option<Decimal>,
  /// Associated closing value.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  fill_close_value: Option<Decimal>,
  /// Associated closing fee.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  fill_close_fee: Option<Decimal>,
  /// Associated opening size.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  fill_open_size: Option<Decimal>,
  /// Associated opening value.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  fill_open_value: Option<Decimal>,
  /// Associated opening fee.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  fill_open_fee: Option<Decimal>,
  /// Associated execution price.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  fill_price: Option<Decimal>,
  /// Associated liquidation fee.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  liquidate_fee: Option<Decimal>,
  /// Associated realized PnL.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  realize_pnl: Option<Decimal>,
  /// Whether caused by liquidation.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_liquidate: Option<bool>,
  /// Whether caused by auto-deleveraging.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_deleverage: Option<bool>,
  /// Funding settlement timestamp (`"0"` if unused).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_ts_ms_empty_as_none"
    )
  )]
  funding_time: Option<TimestampMs>,
  /// Funding rate applied.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  funding_rate: Option<Decimal>,
  /// Index price used for funding.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  funding_index_price: Option<Decimal>,
  /// Oracle price used for funding.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  funding_oracle_price: Option<Decimal>,
  /// Position size at funding settlement.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  funding_position_size: Option<Decimal>,
  /// Related deposit ID (`"0"` when unused).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  deposit_id: Option<TransferId>,
  /// Related withdrawal ID (`"0"` when unused).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  withdraw_id: Option<TransferId>,
  /// Related transfer-in ID (`"0"` when unused).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  transfer_in_id: Option<TransferId>,
  /// Related transfer-out ID (`"0"` when unused).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  transfer_out_id: Option<TransferId>,
  /// Transfer reason classification.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  transfer_reason: Option<TransferReason>,
  /// Related order ID (`"0"` when unused).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  order_id: Option<OrderId>,
  /// Related order fill transaction ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  order_fill_transaction_id: Option<TransactionId>,
  /// Related order account ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  order_account_id: Option<AccountId>,
  /// Related contract ID (`"0"` when unused).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  position_contract_id: Option<ContractId>,
  /// Related position transaction ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  position_transaction_id: Option<TransactionId>,
  /// Forced withdrawal ID (`"0"` when unused).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  force_withdraw_id: Option<TransferId>,
  /// Forced trade ID (`"0"` when unused).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  force_trade_id: Option<TransactionId>,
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
  /// Censoring and L2 batch confirmation status.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  censor_status: Option<CensorStatus>,
  /// Censor sequence number.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_str_or_num"
    )
  )]
  censor_tx_id: Option<u64>,
  /// Censor processing timestamp in Unix milliseconds.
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
  /// L2 rejection timestamp (`"0"` if not rejected).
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
  /// L2 approval timestamp (`"0"` if pending).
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

/// Request payload for `POST /api/v2/private/account/updateLeverageSetting`.
///
/// Setting `contract_id` to `ContractId::new(0)` updates the account's default leverage.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct UpdateLeverageRequest {
  /// Target account identifier.
  account_id: AccountId,
  /// Target contract identifier (`0` updates the account-wide default).
  contract_id: ContractId,
  /// Desired leverage multiplier (for example, `"10"`, `"50"`).
  leverage: Decimal,
}

/// Request payload for `POST /api/v2/private/account/setMarginMode` (requires EIP-712
/// `SetMarginPreferenceParams` signed by the trading signer key).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SetMarginModeRequest {
  /// Target account identifier.
  account_id: AccountId,
  /// Target contract identifier.
  contract_id: ContractId,
  /// Target margin mode (`"0"` = cross, `"1"` = isolated).
  margin_mode: MarginMode,
  /// EIP-712 signature nonce.
  l2_nonce: Nonce,
  /// EIP-712 expiration timestamp in Unix milliseconds.
  l2_expire_time: TimestampMs,
  /// Delegated trading signer EVM address (`0x`-prefixed).
  signer: EvmAddress,
  /// `0x`-prefixed EIP-712 signature hex string.
  l2_signature: HexData,
}
