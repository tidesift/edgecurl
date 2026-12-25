//! Public metadata, server time, coin catalog, contract specifications, and risk-tier models.

use std::collections::BTreeMap;

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

pub use crate::error::{ApiResponse, PageData, ResponseEnvelope};
use crate::{
  decimal::{Decimal, HexU64, HexU128},
  ids::{AccountId, CoinId, CoinName, ContractId, ContractName, EvmAddress, HexData, TimestampMs},
};

/// Server clock response returned by `GET /api/v2/public/meta/getServerTime`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ServerTime {
  /// Server Unix timestamp in milliseconds (quoted string on wire).
  time_millis: TimestampMs,
}

/// Collateral or base coin specification inside [`MetaData::coin_list`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Coin {
  /// Unique coin identifier (for example, `"1000"` for USDC).
  coin_id: CoinId,
  /// Display coin symbol (for example, `"USDC"`, `"BTC"`).
  coin_name: CoinName,
  /// Minimum settlement quantity increment.
  step_size: Decimal,
  /// Minimum display quantity increment.
  show_step_size: Decimal,
  /// Coin icon URL.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  icon_url: Utf8Bytes,
  /// Optional L2 asset identifier (`0x`-prefixed hex; `null` on synthetic-only base coins).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      alias = "starkExAssetId",
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_hex_data_empty_as_none"
    )
  )]
  asset_id: Option<HexData>,
  /// Optional L2 scaling resolution (`"0xf4240"` = `1_000_000` for USDC; `null` on non-collateral coins).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      alias = "starkExResolution",
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_hex_u64_empty_as_none"
    )
  )]
  resolution: Option<HexU64>,
}

/// Margin risk-limit tier inside [`Contract::risk_tier_list`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct RiskTier {
  /// 1-based risk tier index.
  tier: u32,
  /// Inclusive upper position notional value bound for this tier.
  position_value_upper_bound: Decimal,
  /// Maximum leverage permitted in this tier.
  max_leverage: Decimal,
  /// Maintenance margin rate fraction for this tier.
  maintenance_margin_rate: Decimal,
  /// Encoded L2 maintenance risk factor (`risk / 2^32`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      alias = "starkExRisk",
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_hex_u64_empty_as_none"
    )
  )]
  risk: Option<HexU64>,
  /// Encoded L2 position upper bound (`0..=u128::MAX`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      alias = "starkExUpperBound",
      skip_serializing_if = "Option::is_none"
    )
  )]
  upper_bound: Option<HexU128>,
}

/// Perpetual contract specification inside [`MetaData::contract_list`].
///
/// Models all 42 live mainnet V2 fields (including Stock Perps `isStock`, FX Perps `isFx`,
/// oracle price signers, and TP/SL spread protection thresholds) as well as legacy `starkEx*`
/// documentation field aliases.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Contract {
  /// Unique contract identifier (for example, `"30000001"` for `BTCUSDC`).
  contract_id: ContractId,
  /// Display contract symbol (for example, `"BTCUSDC"`).
  contract_name: ContractName,
  /// Base / synthetic asset coin ID.
  base_coin_id: CoinId,
  /// Quote / collateral coin ID (for example, `"1000"` for USDC).
  quote_coin_id: CoinId,
  /// Minimum price increment.
  tick_size: Decimal,
  /// Minimum order quantity increment.
  step_size: Decimal,
  /// Minimum allowed order size.
  min_order_size: Decimal,
  /// Maximum allowed single-order size.
  max_order_size: Decimal,
  /// Maximum limit buy price ratio above oracle price.
  max_order_buy_price_ratio: Decimal,
  /// Minimum limit sell price ratio below oracle price.
  min_order_sell_price_ratio: Decimal,
  /// Maximum position size per account.
  max_position_size: Decimal,
  /// Maximum aggregate market position size, if exposed.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  max_market_position_size: Option<Decimal>,
  /// Risk-limit margin tiers ordered by ascending `tier`.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  risk_tier_list: ThinVec<RiskTier>,
  /// Default taker fee rate.
  default_taker_fee_rate: Decimal,
  /// Default maker fee rate.
  default_maker_fee_rate: Decimal,
  /// Initial default account leverage for this contract.
  default_leverage: Decimal,
  /// Liquidation fee rate.
  liquidate_fee_rate: Decimal,
  /// Whether trading is enabled on this contract.
  enable_trade: bool,
  /// Whether the contract is displayed on the trading UI.
  enable_display: bool,
  /// Whether opening new positions is permitted (`false` = reduce-only).
  enable_open_position: bool,
  /// Whether booster credit is enabled for this contract.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  enable_booster_credit: Option<bool>,
  /// Whether this contract tracks an underlying equity / stock perpetual.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_stock: Option<bool>,
  /// Whether this contract tracks an underlying foreign-exchange perpetual.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_fx: Option<bool>,
  /// Baseline funding interest rate.
  funding_interest_rate: Decimal,
  /// Impact margin notional for funding calculations.
  funding_impact_margin_notional: Decimal,
  /// Quote-denominated impact margin notional, if present.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  funding_quote_impact_margin_notional: Option<Decimal>,
  /// Upper clamp on funding rate.
  funding_max_rate: Decimal,
  /// Lower clamp on funding rate.
  funding_min_rate: Decimal,
  /// Funding settlement cadence in minutes (for example, `240`).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_str_or_num"))]
  funding_rate_interval_min: u64,
  /// Comma-separated order book tick grouping options (for example, `"0.1,1,5,10"`).
  #[view(get(const = false))]
  display_digit_merge: Utf8Bytes,
  /// Maximum leverage displayed in UI sliders.
  display_max_leverage: Decimal,
  /// Minimum leverage displayed in UI sliders.
  display_min_leverage: Decimal,
  /// Whether the UI displays a "New" badge.
  display_new_icon: bool,
  /// Whether the UI displays a "Hot" badge.
  display_hot_icon: bool,
  /// Backing matching-engine partition name.
  #[view(get(const = false))]
  match_server_name: Utf8Bytes,
  /// Maximum open size reduction ratio per step, if present.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  open_size_reduce_ratio: Option<Decimal>,
  /// TP/SL spread protection threshold fraction, if present.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  tpsl_spread_protection_threshold: Option<Decimal>,
  /// L2 synthetic asset identifier (`0x`-prefixed hex).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      alias = "starkExSyntheticAssetId",
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_hex_data_empty_as_none"
    )
  )]
  synthetic_asset_id: Option<HexData>,
  /// Fixed-point L2 synthetic quantity scaling resolution (decimal or `0x` hex).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      alias = "starkExResolution",
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_hex_u64_empty_as_none"
    )
  )]
  resolution: Option<HexU64>,
  /// Minimum oracle signature quorum required to accept a price update.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      alias = "starkExOraclePriceQuorum",
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_hex_u64_empty_as_none"
    )
  )]
  oracle_price_quorum: Option<HexU64>,
  /// Signed oracle asset identifiers (for example, `["BTCUSD", ...]`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      alias = "oraclePriceSignedAssetId",
      alias = "starkExOraclePriceSignedAssetId"
    )
  )]
  oracle_price_signed_asset_ids: ThinVec<Utf8Bytes>,
  /// Authorized oracle signer addresses / public keys.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      alias = "oraclePriceSigner",
      alias = "starkExOraclePriceSigner"
    )
  )]
  oracle_price_signers: ThinVec<Utf8Bytes>,
}

/// Global exchange configuration inside [`MetaData::global`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct GlobalConfig {
  /// Application display name (`"edgeX"`).
  #[view(get(const = false))]
  app_name: Utf8Bytes,
  /// Deployment environment (`"mainnet"`, `"testnet"`, `"dev"`).
  #[view(get(const = false))]
  app_env: Utf8Bytes,
  /// Canonical frontend signing origin (`"https://pro.edgex.exchange"`).
  #[view(get(const = false))]
  app_only_sign_on: Utf8Bytes,
  /// EDGE Chain EIP-712 chain ID (`"0xd0f"` = `3343` on mainnet).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      alias = "starkExChainId",
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_hex_u64_empty_as_none"
    )
  )]
  chain_id: Option<HexU64>,
  /// Native decimal chain ID (`"3343"` on mainnet; preferred EIP-712 domain chain ID when set).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_hex_u64_empty_as_none"
    )
  )]
  native_chain_id: Option<HexU64>,
  /// EIP-712 verifying contract address (`0xeeb3fb05cca17745cbdf193a9b16537efb68fac8` on mainnet).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      alias = "starkExContractAddress",
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_evm_address_empty_as_none"
    )
  )]
  contract_address: Option<EvmAddress>,
  /// Primary collateral coin identifier (`"1000"` for USDC).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  collateral_coin_id: Option<CoinId>,
  /// Optional inline collateral coin metadata (emitted in some environments).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      alias = "starkExCollateralCoin",
      skip_serializing_if = "Option::is_none"
    )
  )]
  collateral_coin: Option<Coin>,
  /// Booster collateral ratio.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  booster_ratio: Option<Decimal>,
  /// Chase-order price bound ratio.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  chase_price_bound_ratio: Option<Decimal>,
  /// Demo / sandbox self-claim faucet amount.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  demo_self_claim_amount: Option<Decimal>,
  /// Demo / sandbox equity threshold for self-claim eligibility.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  demo_self_claim_equity_threshold: Option<Decimal>,
  /// Fee recipient account ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  fee_account_id: Option<AccountId>,
  /// Optional fee account L2 key.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_hex_data_empty_as_none"
    )
  )]
  fee_account_l2_key: Option<HexData>,
  /// Asset pool account ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  pool_account_id: Option<AccountId>,
  /// Asset pool L2 key.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_hex_data_empty_as_none"
    )
  )]
  pool_account_l2_key: Option<HexData>,
  /// Fast-withdrawal account ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  fast_withdraw_account_id: Option<AccountId>,
  /// Fast-withdrawal account L2 key.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_hex_data_empty_as_none"
    )
  )]
  fast_withdraw_account_l2_key: Option<HexData>,
  /// Maximum fast-withdrawal amount.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  fast_withdraw_max_amount: Option<Decimal>,
  /// Fast-withdrawal registry EVM contract address.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_evm_address_empty_as_none"
    )
  )]
  fast_withdraw_registry_address: Option<EvmAddress>,
  /// Funding submission validity window in seconds.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      alias = "starkExFundingValidityPeriod",
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_str_or_num"
    )
  )]
  funding_validity_period: Option<u64>,
  /// Oracle price submission validity window in seconds.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      alias = "starkExPriceValidityPeriod",
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_str_or_num"
    )
  )]
  price_validity_period: Option<u64>,
  /// Encoded maximum funding rate cap.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      alias = "starkExMaxFundingRate",
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_str_or_num"
    )
  )]
  max_funding_rate: Option<u64>,
  /// Optional order Merkle tree height (legacy metadata field).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      alias = "starkExOrdersTreeHeight",
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u32_str_or_num"
    )
  )]
  orders_tree_height: Option<u32>,
  /// Optional position Merkle tree height (legacy metadata field).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      alias = "starkExPositionsTreeHeight",
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u32_str_or_num"
    )
  )]
  positions_tree_height: Option<u32>,
  /// Isolated margin signer permission bitmask (`"0x10"`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_hex_data_empty_as_none"
    )
  )]
  isolated_margin_sign_permission: Option<HexData>,
  /// Isolated margin delegated signer EVM address.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_evm_address_empty_as_none"
    )
  )]
  isolated_margin_signer: Option<EvmAddress>,
  /// Scheduled maintenance notice (empty string when operating normally).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  maintenance_reason: Option<Utf8Bytes>,
  /// Minimum internal transfer amount.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  min_transfer_size: Option<Decimal>,
  /// Perpetuals vault EVM contract address on EDGE Chain.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_evm_address_empty_as_none"
    )
  )]
  perp_vault_address: Option<EvmAddress>,
  /// Spot vault EVM contract address on EDGE Chain.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_evm_address_empty_as_none"
    )
  )]
  spot_vault_address: Option<EvmAddress>,
  /// Default transfer coin ID (`"1000"`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  transfer_coin_id: Option<CoinId>,
  /// Whether transfer rate limiting is enabled.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  transfer_limit_enable: Option<bool>,
  /// ERC-20 transfer token address on EDGE Chain (mainnet USDC).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_evm_address_empty_as_none"
    )
  )]
  transfer_token_address: Option<EvmAddress>,
  /// ERC-20 decimal precision of `transfer_token_address` (`6` for USDC).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u32_str_or_num"
    )
  )]
  transfer_token_decimals: Option<u32>,
  /// Maximum TWAP order duration in seconds (`"86400"`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_str_or_num"
    )
  )]
  twap_max_runtime: Option<u64>,
  /// Minimum TWAP order duration in seconds (`"300"`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_str_or_num"
    )
  )]
  twap_min_runtime: Option<u64>,
}

impl GlobalConfig {
  /// Returns the effective EIP-712 signing chain ID (`native_chain_id` if present, else `chain_id`).
  #[inline]
  pub const fn effective_chain_id(&self) -> Option<HexU64> {
    match self.native_chain_id {
      Some(id) => Some(id),
      None => self.chain_id,
    }
  }
}

/// Token configuration on a supported bridge chain inside [`ChainConfig::token_list`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MultiChainToken {
  /// Optional internal coin identifier (`"1000"`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  coin_id: Option<CoinId>,
  /// Token symbol (`"USDC"`).
  #[view(get(const = false))]
  token: Utf8Bytes,
  /// On-chain ERC-20 contract address.
  token_address: EvmAddress,
  /// Token decimals (`6` for USDC, `18` for ETH/BSC).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u32_str_or_num"
    )
  )]
  decimals: Option<u32>,
  /// Token icon URL.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  icon_url: Utf8Bytes,
  /// Whether deposits are enabled for this token.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  deposit_enable: Option<bool>,
  /// Deposit routing type (for example, `"NORMAL"`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  deposit_type: Option<Utf8Bytes>,
  /// Minimum deposit size, if specified.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  min_deposit_size: Option<Decimal>,
  /// Minimum withdrawal size, if specified.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  min_withdraw_size: Option<Decimal>,
  /// Whether withdrawals are enabled for this token.
  #[cfg_attr(feature = "serde", serde(default))]
  withdraw_enable: bool,
  /// Proportional withdrawal fee rate, if specified.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  withdraw_fee_rate: Option<Decimal>,
  /// Minimum withdrawal fee, if specified.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  withdraw_min_fee: Option<Decimal>,
  /// Whether the token has been pulled off the bridge UI.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pull_off: Option<bool>,
  /// Whether a fixed conversion rate is applied.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  use_fixed_rate: Option<bool>,
  /// Fixed conversion rate, if enabled.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  fixed_rate: Option<Decimal>,
}

/// Supported deposit / withdrawal / CCTP bridge chain entry inside [`MultiChainConfig::chain_list`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ChainConfig {
  /// Display chain name (for example, `"Edge"`, `"Arbitrum"`).
  #[view(get(const = false))]
  chain: Utf8Bytes,
  /// EVM chain identifier (`"3343"` for EDGE Chain mainnet).
  chain_id: HexU64,
  /// Chain icon URL.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  chain_icon_url: Utf8Bytes,
  /// Native gas token symbol (`"ETH"`, `"BNB"`).
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  gas_token: Utf8Bytes,
  /// Public RPC URL for this chain.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  rpc_url: Utf8Bytes,
  /// App-facing RPC URL for this chain.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  app_rpc_url: Utf8Bytes,
  /// Block explorer transaction URL prefix.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  web_tx_url: Utf8Bytes,
  /// Nominal block time in seconds.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_str_or_num"
    )
  )]
  block_time: Option<u64>,
  /// Required confirmation count for deposits.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_str_or_num"
    )
  )]
  tx_confirm: Option<u64>,
  /// Bridge vault EVM address (may be empty string `""` on non-vault chains).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_evm_address_empty_as_none"
    )
  )]
  vault_address: Option<EvmAddress>,
  /// Bridge contract address (legacy/testnet schema).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_evm_address_empty_as_none"
    )
  )]
  contract_address: Option<EvmAddress>,
  /// Loading-zone contract address (wire key `"loadingzoneAddress"`).
  #[cfg_attr(
    feature = "serde",
    serde(
      rename = "loadingzoneAddress",
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_evm_address_empty_as_none"
    )
  )]
  loading_zone_address: Option<EvmAddress>,
  /// Circle CCTP domain identifier.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u32_str_or_num"
    )
  )]
  cctp_domain: Option<u32>,
  /// Circle CCTP MessageTransmitter contract address.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_evm_address_empty_as_none"
    )
  )]
  cctp_message_transmitter: Option<EvmAddress>,
  /// Circle CCTP TokenMessenger contract address.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_evm_address_empty_as_none"
    )
  )]
  cctp_token_messenger: Option<EvmAddress>,
  /// Circle CCTP vault relayer contract address.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_evm_address_empty_as_none"
    )
  )]
  cctp_vault_relayer: Option<EvmAddress>,
  /// Circle CCTP minimum finality threshold (wire key `"cctpMinFinalitythreshold"`).
  #[cfg_attr(
    feature = "serde",
    serde(
      rename = "cctpMinFinalitythreshold",
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_str_or_num"
    )
  )]
  cctp_min_finality_threshold: Option<u64>,
  /// Maximum resolved CCTP relayer fee.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  cctp_resolved_max_fee: Option<Decimal>,
  /// Optional CCTP target chain label.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  cctp_target: Option<Utf8Bytes>,
  /// Supported ERC-20 / native tokens on this chain.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  token_list: ThinVec<MultiChainToken>,
  /// Optional legacy deposit gas-fee-less flag.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  deposit_gas_fee_less: Option<bool>,
  /// Optional legacy withdrawal gas-fee-less flag.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  withdraw_gas_fee_less: Option<bool>,
  /// Optional legacy fee-less flag.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  fee_less: Option<bool>,
  /// Optional legacy gas-less flag.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  gas_less: Option<bool>,
  /// Optional legacy bridge fee rate.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  fee_rate: Option<Decimal>,
  /// Optional legacy minimum bridge fee.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  min_fee: Option<Decimal>,
  /// Optional account-abstraction deposit flag.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  allow_aa_deposit: Option<bool>,
  /// Optional account-abstraction withdrawal flag.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  allow_aa_withdraw: Option<bool>,
  /// Optional direct deposit enable flag.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  allow_deposit: Option<bool>,
  /// Optional direct withdrawal enable flag.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  allow_withdraw: Option<bool>,
}

/// Multi-chain bridge configuration inside [`MetaData::multi_chain`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MultiChainConfig {
  /// Optional primary bridge coin ID (emitted in legacy/testnet responses).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  coin_id: Option<CoinId>,
  /// Optional global maximum withdrawal limit.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  max_withdraw: Option<Decimal>,
  /// Optional global minimum withdrawal limit.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  min_withdraw: Option<Decimal>,
  /// Optional global minimum deposit limit.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  min_deposit: Option<Decimal>,
  /// Supported EVM and CCTP bridge chains.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  chain_list: ThinVec<ChainConfig>,
}

/// Campaign reward coin display entry inside [`CampaignConfig::reward_coin_list`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct RewardCoin {
  /// Reward coin identifier.
  coin_id: CoinId,
  /// Reward coin symbol.
  coin_name: CoinName,
  /// Display step size for reward balances.
  display_step_size: Decimal,
  /// UI display ordering index.
  sort_order: i32,
}

/// Referral / campaign metadata inside [`MetaData::campaign`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CampaignConfig {
  /// Supported campaign reward coins.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  reward_coin_list: ThinVec<RewardCoin>,
}

/// Copy-trading global parameters inside [`MetaData::copy_trade`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CopyTradeConfig {
  /// Delegated copy-trading signer EVM address.
  copy_signer_address: EvmAddress,
  /// Optional default maximum slippage percentage.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  default_max_slippage: Option<Decimal>,
  /// Contract IDs eligible for copy-trading filter lists.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  filter_contracts: ThinVec<ContractId>,
  /// Funding signer permission bitmask.
  funding_signer_permissions: HexData,
  /// Maximum allowed copy-trading leverage.
  leverage_max: u32,
  /// Minimum allowed copy-trading leverage.
  leverage_min: u32,
  /// Optional maximum fixed investment amount.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  max_fixed_amount: Option<Decimal>,
  /// Maximum concurrent active copy-trading relationships per account.
  max_running_relationships: u32,
  /// Minimum fixed order amount.
  min_fixed_amount: Decimal,
  /// Minimum total copy-trading investment amount.
  min_invest_amount: Decimal,
  /// Minimum proportional order amount.
  min_proportional_order_amount: Decimal,
  /// Contract IDs selectable for copy-trading.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  selectable_contracts: ThinVec<ContractId>,
  /// Whether follower counts are displayed publicly.
  show_follower_count: bool,
  /// Maximum configurable slippage percentage.
  slippage_max: Decimal,
  /// Minimum configurable slippage percentage.
  slippage_min: Decimal,
  /// Trading API key permission bitmask.
  trading_key_permissions: HexData,
  /// Trading signer permission bitmask.
  trading_signer_permissions: HexData,
}

/// Complete exchange metadata returned by `GET /api/v2/public/meta/getMetaData` and WebSocket
/// `metadata` pushes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MetaData {
  /// Global exchange configuration (EIP-712 chain ID, verifying contract, vaults, limits).
  global: GlobalConfig,
  /// Catalog of supported coins and collateral tokens.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  coin_list: ThinVec<Coin>,
  /// Catalog of perpetual contracts (crypto, stock, and FX perps).
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  contract_list: ThinVec<Contract>,
  /// Optional multi-chain bridge & CCTP configuration.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  multi_chain: Option<MultiChainConfig>,
  /// Optional referral / campaign metadata.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  campaign: Option<CampaignConfig>,
  /// Optional copy-trading configuration.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  copy_trade: Option<CopyTradeConfig>,
  /// Optional display-alias contract ID mapping (`alias_contract_id -> canonical_contract_id`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  contract_display_aliases: Option<BTreeMap<ContractId, ContractId>>,
}
