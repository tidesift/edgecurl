#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]
#![cfg_attr(not(feature = "std"), no_std)]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![cfg_attr(docsrs, allow(unused_attributes))]
#![deny(missing_docs)]

#[cfg(all(not(feature = "std"), not(test), feature = "alloc"))]
extern crate alloc as std;

#[cfg(all(not(feature = "std"), test))]
#[allow(unused_extern_crates, reason = "unit tests use std in no_std builds")]
extern crate std;

/// The version of this crate, as `Cargo.toml` declares it.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[macro_use]
mod macros;

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
mod utils;

/// Exact base-10 decimal seam and hexadecimal integer codecs for edgeX V2 wire values.
pub mod decimal;

/// Closed and open protocol enumerations for edgeX V2 REST and WebSocket APIs.
pub mod enums;

/// Uniform REST response envelopes, cursor pagination, and parse/validation errors.
pub mod error;

/// Strongly-typed edgeX V2 identifiers, nonces, addresses, and unit-explicit timestamps.
pub mod ids;

/// REST `/api/v2` and Unified Asset (`/api/v1/private/unified-asset`) wire models.
pub mod rest;

/// WebSocket v1 (`/api/v1/public/ws` and `/api/v1/private/ws`) wire models.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod ws;

pub use decimal::{Decimal, HexU64, HexU128};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use enums::{
  AccountStatus, CensorStatus, CollateralTransactionType, LiquidityLevel, OrderStatus, OrderType,
  PositionTransactionType, ResponseCode, TimeInForce, TransferReason, TransferStatus,
  WsTradeEventKind,
};
pub use enums::{
  DepthLevel, DepthType, FillDirection, KlineInterval, KlinePriceType, MarginMode, OrderSide,
  WsDataType,
};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use error::{ApiError, ApiResponse, EnvelopeError, PageData, ResponseEnvelope};
pub use error::{
  Empty, InvalidEvmAddressError, InvalidHexDataError, InvalidMarginModeError, ParseDecimalError,
  ParseEnumError, ParseHexIntError,
};
pub use ids::{
  AccountId, CoinId, ContractId, KlineId, Nonce, OrderId, StringId, TimestampMs, TimestampMsStr,
  TimestampSec, TransactionId, TransferId, UserId,
};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use ids::{
  ClientOrderId, ClientTransferId, CoinName, ContractName, EvmAddress, HexData, PageOffset,
  SessionId, TicketId,
};
pub use packvec::{ThinVec, Utf8Bytes};

#[cfg(any(feature = "std", feature = "alloc"))]
#[inline]
pub(crate) fn utf8_from_string(s: std::string::String) -> Utf8Bytes {
  #[cfg(target_has_atomic = "ptr")]
  {
    Utf8Bytes::from(s)
  }
  #[cfg(not(target_has_atomic = "ptr"))]
  {
    Utf8Bytes::copy_from_str(s.as_str())
  }
}

#[cfg(test)]
mod tests;
