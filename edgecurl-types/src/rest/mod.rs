//! REST `/api/v2` and Unified Asset (`/api/v1/private/unified-asset`) wire models.

/// Canonical production REST API host (`https://edgex-prod-v2.edgex.exchange`).
pub const REST_MAINNET_BASE_URL: &str = "https://edgex-prod-v2.edgex.exchange";

/// Canonical production Unified Asset / Spot API host (`https://spot.edgex.exchange`).
pub const ASSET_MAINNET_BASE_URL: &str = "https://spot.edgex.exchange";

/// Public metadata, server time, coins, perpetual contracts, risk tiers, and global config models.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod meta;

/// Public market data models (tickers, order book depth, K-lines, funding rates, market status,
/// and public trades).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod quote;

/// Private authenticated account, order, transfer, withdrawal, and unified-asset models.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod private;
