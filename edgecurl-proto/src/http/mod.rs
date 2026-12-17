//! Transport-blind edgeX V2 REST (`/api/v2/*`) and Unified Asset / Spot
//! (`/api/v1/private/unified-asset/*`) operations.

/// Private account, collateral, position, leverage, and margin-mode operations.
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub mod account;
/// Unified Asset / Spot API operations routed to `EndpointHost::SpotRest`.
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub mod asset;
/// Core `HttpOperation` trait, multi-host `EncodedRequest`, and `ResponseEnvelope` decoders.
pub mod operation;
/// Private order placement, cancellation, max-size, query, and fill history operations.
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub mod order;
/// Public unauthenticated metadata, ticker, depth, kline, market status, and funding operations.
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub mod public;
/// Private inter-account transfer and L2 withdrawal operations.
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub mod transfer;

pub use operation::AuthRequirement;
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use operation::EncodedRequest;
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use operation::{
  HttpOperation, decode_edgex_envelope, decode_edgex_error, decode_edgex_response,
  decode_edgex_void,
};
pub use tidecurl_utils::HttpMethod;
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use tidecurl_utils::{DefaultJsonCodec, JsonCodec, SerdeJson};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use tidecurl_utils::{EncodedBody, QueryBuilder};
