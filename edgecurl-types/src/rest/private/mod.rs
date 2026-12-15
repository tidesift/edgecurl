//! Private authenticated V2 REST models (account, order, transfer, withdrawal, and unified-asset).

use packvec::Utf8Bytes;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::ids::HexData;

/// Account, collateral, position, leverage, and margin-mode models (`/api/v2/private/account/*`).
pub mod account;

/// Unified Asset / Spot API deposit, withdrawal, and dynamic EIP-712 models
/// (`https://spot.edgex.exchange/api/v1/private/unified-asset/*`).
pub mod asset;

/// Order placement, cancellation, query, and fill history models (`/api/v2/private/order/*`).
pub mod order;

/// Inter-account transfer and withdrawal models (`/api/v2/private/transfer/*`).
pub mod transfer;

pub use account::*;
pub use asset::*;
pub use order::*;
pub use transfer::*;

/// Structured L2 signature components `(r, s, v)` returned inside settled order, transfer, and
/// oracle price records.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct L2Signature {
  /// Signature `r` coordinate (`0x`-prefixed hex).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_hex_data_empty_as_none"
    )
  )]
  r: Option<HexData>,
  /// Signature `s` coordinate (`0x`-prefixed hex).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_hex_data_empty_as_none"
    )
  )]
  s: Option<HexData>,
  /// Optional recovery ID `v` (often `""` on wire).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  v: Option<Utf8Bytes>,
}
