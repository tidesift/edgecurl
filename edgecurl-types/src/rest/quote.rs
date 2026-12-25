//! Public market data wire models (`getTicker`, `getDepth`, `getKline`, `getMultiContractKline`,
//! `getMarketStatus`, `getLatestFundingRate`, `getFundingRatePage`, and WS `trades`).

use packvec::ThinVec;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  decimal::Decimal,
  enums::{DepthType, KlineInterval, KlinePriceType, LiquidityLevel},
  ids::{ContractId, ContractName, KlineId, OrderId, TicketId, TimestampMs},
};

/// 24-hour market ticker returned by `GET /api/v2/public/quote/getTicker` and WebSocket
/// `ticker.{contractId}` / `ticker.all.1s`.
///
/// Live WebSocket `ticker` snapshots include `bestBidPrice`, `bestAskPrice`, `marketOpen`, and
/// `liquidity` (for select FX/stock contracts), which REST `getTicker` omits.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Ticker {
  /// Contract identifier.
  contract_id: ContractId,
  /// Contract display symbol (for example, `"BTCUSDC"`).
  contract_name: ContractName,
  /// 24-hour absolute price change.
  price_change: Decimal,
  /// 24-hour relative price change fraction.
  price_change_percent: Decimal,
  /// 24-hour trade count (quoted string on wire).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_str_or_num"))]
  trades: u64,
  /// 24-hour traded volume in base units.
  size: Decimal,
  /// 24-hour traded notional value in quote units.
  value: Decimal,
  /// 24-hour highest traded price.
  high: Decimal,
  /// 24-hour lowest traded price.
  low: Decimal,
  /// 24-hour opening price.
  open: Decimal,
  /// 24-hour closing price.
  close: Decimal,
  /// Timestamp when `high` occurred in Unix milliseconds.
  high_time: TimestampMs,
  /// Timestamp when `low` occurred in Unix milliseconds.
  low_time: TimestampMs,
  /// Start of the 24-hour rolling window in Unix milliseconds.
  start_time: TimestampMs,
  /// End of the 24-hour rolling window in Unix milliseconds.
  end_time: TimestampMs,
  /// Latest executed trade price.
  last_price: Decimal,
  /// Current index price.
  index_price: Decimal,
  /// Current oracle price.
  oracle_price: Decimal,
  /// Current mark price (may equal `oracle_price`; optional on minimal SDK fixtures).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  mark_price: Option<Decimal>,
  /// Current open interest in base units.
  open_interest: Decimal,
  /// Latest settled funding rate.
  funding_rate: Decimal,
  /// Latest funding settlement timestamp in Unix milliseconds.
  funding_time: TimestampMs,
  /// Next scheduled funding settlement timestamp in Unix milliseconds.
  next_funding_time: TimestampMs,
  /// Best bid price (emitted on WebSocket `ticker` snapshots; omitted by REST `getTicker`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  best_bid_price: Option<Decimal>,
  /// Best ask price (emitted on WebSocket `ticker` snapshots; omitted by REST `getTicker`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  best_ask_price: Option<Decimal>,
  /// Whether the underlying market is currently open (emitted on WebSocket `ticker` pushes).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  market_open: Option<bool>,
  /// Market liquidity regime (`HIGH`, `MEDIUM`, or `LOW`), emitted on WebSocket `ticker` pushes
  /// for select FX and stock contracts.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  liquidity: Option<LiquidityLevel>,
}

/// Single price level inside [`OrderBook`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BookLevel {
  /// Price of this order book level.
  price: Decimal,
  /// Resting base quantity at `price` (`"0"` indicates removal on incremental WS depth diffs).
  size: Decimal,
}

/// L2 order book snapshot or incremental diff returned by `GET /api/v2/public/quote/getDepth`
/// and WebSocket `depth.{contractId}.{15|200}`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderBook {
  /// Starting order book version covered by this frame (quoted string on wire).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_str_or_num"
    )
  )]
  start_version: Option<u64>,
  /// Ending order book version covered by this frame (quoted string on wire).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_str_or_num"
    )
  )]
  end_version: Option<u64>,
  /// Configured depth level (`15` or `200`).
  level: u32,
  /// Contract identifier.
  contract_id: ContractId,
  /// Contract display symbol.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  contract_name: Option<ContractName>,
  /// Ask levels ordered from best (lowest) ask upward.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  asks: ThinVec<BookLevel>,
  /// Bid levels ordered from best (highest) bid downward.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  bids: ThinVec<BookLevel>,
  /// Snapshot vs. incremental diff discriminator (`SNAPSHOT` or `CHANGED`).
  depth_type: DepthType,
}

impl OrderBook {
  /// Returns the best (highest-priced) bid level, if any.
  #[inline]
  pub fn best_bid(&self) -> Option<&BookLevel> {
    self.bids.first()
  }

  /// Returns the best (lowest-priced) ask level, if any.
  #[inline]
  pub fn best_ask(&self) -> Option<&BookLevel> {
    self.asks.first()
  }
}

/// OHLCV candlestick bar returned by `GET /api/v2/public/quote/getKline`,
/// `GET /api/v2/public/quote/getMultiContractKline`, and WebSocket `kline.*`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Kline {
  /// Unique candlestick record identifier.
  kline_id: KlineId,
  /// Contract identifier.
  contract_id: ContractId,
  /// Contract display symbol.
  contract_name: ContractName,
  /// Candlestick interval (`MINUTE_1`, `HOUR_1`, `DAY_1`, etc.).
  kline_type: KlineInterval,
  /// Bar opening timestamp in Unix milliseconds.
  kline_time: TimestampMs,
  /// Price series source (`LAST_PRICE`, `ORACLE_PRICE`, `INDEX_PRICE`, etc.).
  price_type: KlinePriceType,
  /// Number of trades executed within this bar.
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_str_or_num"))]
  trades: u64,
  /// Base asset volume traded within this bar.
  size: Decimal,
  /// Quote asset notional value traded within this bar.
  value: Decimal,
  /// Highest price in this bar.
  high: Decimal,
  /// Lowest price in this bar.
  low: Decimal,
  /// Opening price of this bar.
  open: Decimal,
  /// Closing price of this bar.
  close: Decimal,
  /// Maker-buy base volume within this bar.
  maker_buy_size: Decimal,
  /// Maker-buy notional value within this bar.
  maker_buy_value: Decimal,
}

/// Per-contract K-line batch returned by `GET /api/v2/public/quote/getMultiContractKline`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MultiContractKline {
  /// Contract identifier.
  contract_id: ContractId,
  /// Candlesticks for `contract_id` (wire key `"klineList"`, alias `"dataList"`).
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default, alias = "dataList"))]
  kline_list: ThinVec<Kline>,
}

/// Stock / FX trading-session status and price band returned by
/// `GET /api/v2/public/quote/getMarketStatus`.
///
/// Note that edgeX V2 encodes `contractId` as a JSON **integer** on this endpoint (`0` when no
/// `contractId` query parameter was passed, or the numeric contract ID such as `30000010`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MarketStatus {
  /// Target contract ID (`0` when queried without a contract filter; JSON integer on wire).
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::contract_id_as_int")
  )]
  contract_id: ContractId,
  /// Whether the market is currently open for trading.
  status: bool,
  /// Whether the market open/closed state was manually forced by operators.
  force: bool,
  /// Latest mark price used to compute circuit-breaker bounds (`"0"` when global).
  mark_price: Decimal,
  /// Lower price limit bound (`"0"` when global).
  limit_low_price: Decimal,
  /// Upper price limit bound (`"0"` when global).
  limit_high_price: Decimal,
}

/// Funding rate observation returned by `GET /api/v2/public/funding/getLatestFundingRate`,
/// `GET /api/v2/public/funding/getFundingRatePage`, and WebSocket `fundingRate.*`.
///
/// Handles three live V2 wire quirks transparently:
/// - `getFundingRatePage` emits `"forecastFundingRate": ""` (empty string -> `None`).
/// - WebSocket `fundingRate.*` pushes emit `"settlement"` instead of `"isSettlement"`.
/// - Legacy documentation emits `"starkExFundingIndex"` where live mainnet emits `"fundingIndex"`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct FundingRate {
  /// Contract identifier.
  contract_id: ContractId,
  /// Funding settlement window timestamp in Unix milliseconds.
  funding_time: TimestampMs,
  /// Funding calculation timestamp in Unix milliseconds.
  funding_timestamp: TimestampMs,
  /// Oracle price at calculation time.
  oracle_price: Decimal,
  /// Index price at calculation time.
  index_price: Decimal,
  /// Mark price at calculation time (present on live mainnet V2 responses).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  mark_price: Option<Decimal>,
  /// Applied or current funding rate.
  funding_rate: Decimal,
  /// Whether this record is an actual funding settlement (`isSettlement` on REST, `settlement` on WS).
  #[cfg_attr(feature = "serde", serde(default, alias = "settlement"))]
  is_settlement: bool,
  /// Forecast next funding rate (`""` on historical page rows, omitted on WS pushes).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  forecast_funding_rate: Option<Decimal>,
  /// Previous settled funding rate.
  previous_funding_rate: Decimal,
  /// Timestamp of the previous funding calculation in Unix milliseconds.
  previous_funding_timestamp: TimestampMs,
  /// Instantaneous premium index.
  premium_index: Decimal,
  /// Time-weighted average premium index.
  avg_premium_index: Decimal,
  /// Premium index observation timestamp in Unix milliseconds.
  premium_index_timestamp: TimestampMs,
  /// Impact margin notional quantity used for impact bid/ask pricing.
  impact_margin_notional: Decimal,
  /// Depth-weighted impact ask price.
  impact_ask_price: Decimal,
  /// Depth-weighted impact bid price.
  impact_bid_price: Decimal,
  /// Baseline interest rate component.
  interest_rate: Decimal,
  /// Predicted funding rate.
  predicted_funding_rate: Decimal,
  /// Funding settlement cadence in minutes (for example, `240`).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_str_or_num"))]
  funding_rate_interval_min: u64,
  /// Cumulative funding index (`fundingIndex` on live V2, `starkExFundingIndex` in legacy docs).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      alias = "starkExFundingIndex",
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  funding_index: Option<Decimal>,
}

/// Public executed trade tick streamed on WebSocket `trades.{contractId}`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PublicTrade {
  /// Unique match ticket UUID (`ticketId`).
  ticket_id: TicketId,
  /// Contract identifier.
  contract_id: ContractId,
  /// Contract display symbol.
  contract_name: ContractName,
  /// Execution price.
  price: Decimal,
  /// Executed base quantity.
  size: Decimal,
  /// Executed notional value (`price * size`).
  value: Decimal,
  /// Execution timestamp in Unix milliseconds.
  time: TimestampMs,
  /// Whether the maker side was the buyer (`true` = seller aggressor, `false` = buyer aggressor).
  is_buyer_maker: bool,
  /// Whether the fill matched at the best available price level.
  is_best_match: bool,
  /// Resting maker order ID.
  maker_order_id: OrderId,
  /// Aggressive taker order ID.
  taker_order_id: OrderId,
}
