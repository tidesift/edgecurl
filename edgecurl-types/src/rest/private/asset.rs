//! Unified Asset / Spot API models (`https://spot.edgex.exchange/api/v1/private/unified-asset/*`).

#![allow(
  clippy::mutable_key_type,
  reason = "packvec::Utf8Bytes has immutable Eq/Ord/Hash; its internal UnsafeCell is layout-only"
)]

use core::fmt;
use std::collections::BTreeMap;

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  decimal::{Decimal, HexU64},
  ids::{ClientTransferId, EvmAddress, HexData, TimestampSec},
};

/// Unified asset flow attempt shared by `getFeeByAssetFlow`, `getEIP712Data`, `getDepositData`,
/// and `submitAssetFlow`.
///
/// Note that `expire_time` on withdrawal attempts is encoded in Unix **seconds** (`TimestampSec`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(attrs(
    inline,
    allow(
      clippy::too_many_arguments,
      reason = "edgeX Unified Asset flow attempt wire object has 8 required fields"
    )
  )),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct UnifiedAssetAttempt {
  /// User EVM wallet address.
  user_address: EvmAddress,
  /// Asset source (`"spot"`, `"perpv2"`, or `"chain-<chainId>"`).
  #[view(new(into), get(const = false))]
  source: Utf8Bytes,
  /// Source account ID or wallet address.
  #[view(new(into), get(const = false))]
  source_account: Utf8Bytes,
  /// Token contract address (`0xEeee...EEeE` for native gas tokens).
  token_address: EvmAddress,
  /// Raw transfer / withdrawal amount string.
  amount: Decimal,
  /// Fee amount string (`"0"` on initial fee quote request).
  fee: Decimal,
  /// Asset destination (`"chain-<chainId>"`, `"spot"`, or `"perpv2"`).
  #[view(new(into), get(const = false))]
  destination: Utf8Bytes,
  /// Destination wallet address or account ID.
  #[view(new(into), get(const = false))]
  destination_account: Utf8Bytes,
  /// Optional Privy wallet address (`0x0000...0000` by default).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_evm_address_empty_as_none"
    )
  )]
  privy_address: Option<EvmAddress>,
  /// Client-defined withdrawal idempotency ID (withdrawals only).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_withdraw_id: Option<ClientTransferId>,
  /// Withdrawal expiration timestamp in Unix **seconds** (withdrawals only).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  expire_time: Option<TimestampSec>,
}

/// Request wrapper `{"attempt": ...}` for `POST getFeeByAssetFlow` and `POST getEIP712Data`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AssetFlowAttemptRequest {
  /// Target deposit or withdrawal attempt.
  attempt: UnifiedAssetAttempt,
}

/// Fee quote returned by `POST /api/v1/private/unified-asset/getFeeByAssetFlow`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AssetFlowFee {
  /// Quoted raw fee amount to subtract from gross withdrawal amount before EIP-712 signing.
  fee: Decimal,
}

/// Request payload for `POST /api/v1/private/unified-asset/getDepositData`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct GetDepositDataRequest {
  /// Chain-to-spot or chain-to-perpv2 deposit attempt.
  attempt: UnifiedAssetAttempt,
  /// Optional backend passthrough payload.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  extra_data: Option<Utf8Bytes>,
}

/// Unsigned EVM transaction calldata returned by `POST /api/v1/private/unified-asset/getDepositData`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct DepositTxData {
  /// Target EVM chain identifier (integer on wire, parsed via [`HexU64`]).
  chain_id: HexU64,
  /// Target contract address to call.
  to: EvmAddress,
  /// ABI-encoded `0x`-prefixed transaction calldata.
  data: HexData,
  /// Native value in wei encoded as a decimal string.
  value: Decimal,
}

/// Request payload for `POST /api/v1/private/unified-asset/submitAssetFlow`.
///
/// The `Debug` implementation redacts `privy_identity_token` so bearer tokens are never leaked to
/// logs.
#[derive(Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SubmitAssetFlowRequest {
  /// Fee-adjusted withdrawal attempt.
  attempt: UnifiedAssetAttempt,
  /// `0x`-prefixed EIP-712 wallet signature produced over the `getEIP712Data` payload.
  user_signature: HexData,
  /// Optional backend passthrough payload.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  extra_data: Option<Utf8Bytes>,
  /// Optional Privy identity token for Privy-authenticated flows.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  privy_identity_token: Option<Utf8Bytes>,
}

impl fmt::Debug for SubmitAssetFlowRequest {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_struct("SubmitAssetFlowRequest")
      .field("attempt", &self.attempt)
      .field("user_signature", &self.user_signature)
      .field("extra_data", &self.extra_data)
      .field(
        "privy_identity_token",
        &self.privy_identity_token.as_ref().map(|_| "[REDACTED]"),
      )
      .finish()
  }
}

/// Acceptance payload returned by `POST /api/v1/private/unified-asset/submitAssetFlow`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SubmitAssetFlowResponse {
  /// Server-assigned asset flow identifier.
  #[view(new(into), get(const = false))]
  flow_id: Utf8Bytes,
}

/// Single Solidity typed-data field descriptor inside [`Eip712TypeDef`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Eip712Field {
  /// Field name (for example, `"userAddress"`, `"amount"`).
  #[view(new(into), get(const = false))]
  name: Utf8Bytes,
  /// Solidity ABI type (for example, `"address"`, `"string"`, `"uint256"`).
  #[view(new(into), get(const = false))]
  #[cfg_attr(feature = "serde", serde(rename = "type"))]
  field_type: Utf8Bytes,
}

/// Server-wrapped EIP-712 type definition (`{"fields": [...]}`) returned by `getEIP712Data`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Eip712TypeDef {
  /// Ordered Solidity fields composing this EIP-712 struct type.
  #[view(get(const = false))]
  fields: ThinVec<Eip712Field>,
}

/// EIP-712 signing domain returned inside [`Eip712TypedDataResponse`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Eip712Domain {
  /// Domain name (for example, `"edgeX Asset Flow"` or `"EdgeX"`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  name: Option<Utf8Bytes>,
  /// Domain version string (`"1"`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  version: Option<Utf8Bytes>,
  /// Optional EIP-712 chain ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_hex_u64_empty_as_none"
    )
  )]
  chain_id: Option<HexU64>,
  /// Verifying contract EVM address.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_evm_address_empty_as_none"
    )
  )]
  verifying_contract: Option<EvmAddress>,
}

/// Server-supplied dynamic EIP-712 typed-data payload returned by
/// `POST /api/v1/private/unified-asset/getEIP712Data`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Eip712TypedDataResponse {
  /// Map from EIP-712 type name (`"EIP712Domain"`, `"AssetFlowAttempt"`, ...) to its field list.
  types: BTreeMap<Utf8Bytes, Eip712TypeDef>,
  /// Primary struct type name to hash and sign.
  #[view(get(const = false))]
  primary_type: Utf8Bytes,
  /// EIP-712 domain separator parameters.
  domain: Eip712Domain,
  /// JSON-encoded message object to sign (`messageJson`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  message_json: Option<Utf8Bytes>,
}
