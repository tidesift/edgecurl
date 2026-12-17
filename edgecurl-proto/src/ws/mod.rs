//! Transport-blind edgeX WebSocket v1 (`/api/v1/{public,private}/ws`) session state machines and
//! deterministic L2 order book state.

/// Deterministic L2 order book state handling edgeX `SNAPSHOT` and incremental `CHANGED` updates.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod book;
/// Sans-I/O authenticated Private WebSocket (`/api/v1/private/ws`) session state machine.
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub mod private_session;
/// Sans-I/O Public WebSocket (`/api/v1/public/ws`) session state machine.
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub mod public_session;

pub use tidecurl_utils::{HeartbeatAction, HeartbeatConfig, HeartbeatTracker, SequenceGap};

#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use book::{BookApplyOutcome, L2BookState};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use private_session::{VersionRegression, WsPrivateEvent, WsPrivateSession};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use public_session::{WsOutbound, WsPublicEvent, WsPublicSession, WsSessionConfig};
