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

/// Pure edgeX V2 wire data models.
pub use edgecurl_types as types;

/// Zero-crypto transport HMAC-SHA256 canonicalization (`X-edgeX-*` headers) and EDGE Chain
/// EIP-712 L2 signing seams.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod auth;
/// Validated multi-host edgeX V2 REST (`edgex-prod-v2`, `spot`) and WebSocket v1 endpoint
/// configuration.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod endpoints;
/// Protocol encoding, decoding, signing, endpoint validation, and WebSocket errors.
pub mod error;
/// Transport-blind edgeX V2 public, private, and Unified Asset REST operations.
pub mod http;
/// edgeX V2 environments, logical hosts, EDGE Chain constants, and HMAC header names.
pub mod network;
/// HTTP rate-limit header parsing and deterministic sliding-window weight budgets.
pub mod rate_limit;
/// Transport-blind edgeX WebSocket v1 (`/api/v1/{public,private}/ws`) session state machines and
/// L2 order book state.
pub mod ws;

#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use auth::{
  EdgeXEip712Domain, EdgeXL2Signer, EdgeXTransportSigner, Eip712SignPayload, LimitOrderSignParams,
  OrderBaseParams, SetMarginPreferenceSignParams, TransferSignParams, TransportAuthHeaders,
  TransportSignRequest, WithdrawalSignParams, build_private_ws_sign_request,
  build_transport_sign_request_get, default_l2_expire_time_ms, encode_hmac_secret_key,
  sign_l2_payload, sign_transport_request, split_and_sort_query_params,
};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use auth::{build_transport_sign_request_post, canonicalize_post_body_params};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use endpoints::{EndpointOptions, Endpoints};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use error::{ApiErrorResponse, DecodeError, WsProtocolError};
pub use error::{EncodeError, EndpointConfigError, EndpointUrlField, SigningError};
pub use http::{AuthRequirement, HttpMethod};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use http::{DefaultJsonCodec, HttpOperation, JsonCodec, SerdeJson};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use http::{EncodedBody, EncodedRequest, QueryBuilder};
pub use network::{EndpointHost, Environment};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use rate_limit::RateLimitBudget;
pub use rate_limit::RateLimitHeaders;
pub use tidecurl_utils::{ClockOffsetTracker, SlidingWindowConfig};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use ws::{BookApplyOutcome, L2BookState};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use ws::{
  VersionRegression, WsOutbound, WsPrivateEvent, WsPrivateSession, WsPublicEvent, WsPublicSession,
  WsSessionConfig,
};

#[cfg(test)]
mod tests;
