//! Inter-account transfer, deposit, and L2 withdrawal models (`/api/v2/private/transfer/*`).

use std::collections::BTreeMap;

use packvec::Utf8Bytes;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use super::L2Signature;
use crate::{
  decimal::{Decimal, HexU64},
  enums::{TransferReason, TransferStatus},
  ids::{
    AccountId, ClientTransferId, CoinId, EvmAddress, HexData, Nonce, TimestampMs, TransactionId,
    TransferId, UserId,
  },
};

/// Request payload for `POST /api/v2/private/transfer/createTransferOut` (requires EIP-712
/// `TransferParams` signature).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(attrs(
    inline,
    allow(
      clippy::too_many_arguments,
      reason = "edgeX V2 createTransferOut wire payload has 9 required transfer and EIP-712 fields"
    )
  )),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TransferRequest {
  /// Sender account ID.
  account_id: AccountId,
  /// Collateral coin ID (`"1000"` for USDC).
  coin_id: CoinId,
  /// Transfer amount in coin units.
  amount: Decimal,
  /// Recipient account ID.
  receiver_account_id: AccountId,
  /// Client-defined idempotency transfer ID.
  client_transfer_id: ClientTransferId,
  /// Transfer reason classification (`USER_TRANSFER`, `FAST_WITHDRAW`, etc.).
  transfer_reason: TransferReason,
  /// EIP-712 L2 signature nonce.
  l2_nonce: Nonce,
  /// EIP-712 expiration timestamp in Unix milliseconds.
  l2_expire_time: TimestampMs,
  /// EIP-712 L2 signature hex string.
  l2_signature: HexData,
  /// Optional recipient L2 key (legacy / SDK compatibility).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_hex_data_empty_as_none"
    )
  )]
  receiver_l2_key: Option<HexData>,
  /// Optional delegated signer EVM address.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_evm_address_empty_as_none"
    )
  )]
  signer: Option<EvmAddress>,
  /// Optional upstream business type tag.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  extra_type: Option<Utf8Bytes>,
  /// Optional upstream business JSON metadata.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  extra_data_json: Option<Utf8Bytes>,
}

/// Alias matching the V2 Transfer API endpoint naming.
pub type CreateTransferOutRequest = TransferRequest;

/// Acceptance payload returned by `POST /api/v2/private/transfer/createTransferOut`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CreateTransferOutResponse {
  /// Created transfer-out record ID (`transferOutId` in REST docs, `id` in SDK responses).
  #[cfg_attr(feature = "serde", serde(alias = "id"))]
  transfer_out_id: TransferId,
}

/// Available transfer-out or withdrawal balance returned by `getTransferOutAvailableAmount` and
/// `getAvailableWithdrawAmount`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TransferAvailableAmount {
  /// Maximum immediately transferable / withdrawable balance.
  available_amount: Decimal,
}

/// Batch available transfer-out balance response (`getBatchTransferOutAvailableAmount`).
///
/// Preserves the exact server wire key `"accountID2trnasferOutAvaliableAmountMap"`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BatchTransferAvailableAmount {
  /// Per-account available transfer-out amounts.
  #[cfg_attr(
    feature = "serde",
    serde(rename = "accountID2trnasferOutAvaliableAmountMap", default)
  )]
  account_id_to_available_amount_map: BTreeMap<AccountId, Decimal>,
  /// Total number of accounts queried.
  total_count: u32,
  /// Number of accounts resolved successfully.
  success_count: u32,
  /// Number of accounts that failed lookup.
  failed_count: u32,
}

/// Incoming internal transfer record returned by `getTransferInById`, `getTransferInPage`, and
/// private WebSocket `TRANSFER_IN_UPDATE`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TransferIn {
  /// Transfer-in record ID.
  id: TransferId,
  /// Recipient user ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  user_id: Option<UserId>,
  /// Recipient account ID.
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
  coin_id: CoinId,
  /// Transferred amount.
  amount: Decimal,
  /// Sender account ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  sender_account_id: Option<AccountId>,
  /// Sender L2 public key.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_hex_data_empty_as_none"
    )
  )]
  sender_l2_key: Option<HexData>,
  /// Matching transfer-out ID on the sender side (`senderTransferOutId` / `transferOutId`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      alias = "transferOutId",
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  sender_transfer_out_id: Option<TransferId>,
  /// Client-defined transfer identifier.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_transfer_id: Option<ClientTransferId>,
  /// Whether this is a conditional transfer.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_condition_transfer: Option<bool>,
  /// Conditional fact registry address (`""` -> `None` when unused).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_evm_address_empty_as_none"
    )
  )]
  condition_fact_registry_address: Option<EvmAddress>,
  /// Conditional fact ERC-20 address (`""` -> `None` when unused).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_evm_address_empty_as_none"
    )
  )]
  condition_fact_erc20_address: Option<EvmAddress>,
  /// Conditional fact amount (`""` -> `None` when unused).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  condition_fact_amount: Option<Decimal>,
  /// Conditional transfer fact hex (`""` -> `None` when unused).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_hex_data_empty_as_none"
    )
  )]
  condition_fact: Option<HexData>,
  /// Transfer reason classification.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  transfer_reason: Option<TransferReason>,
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
  /// Transfer lifecycle status.
  status: TransferStatus,
  /// Linked collateral transaction ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  collateral_transaction_id: Option<TransactionId>,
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
  /// Censor timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_ts_ms_empty_as_none"
    )
  )]
  censor_time: Option<TimestampMs>,
  /// Censor failure code.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  censor_fail_code: Option<Utf8Bytes>,
  /// Censor failure reason.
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
  /// L2 rejection timestamp.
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
  /// L2 approval timestamp.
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

/// Outgoing internal transfer record returned by `getTransferOutById`, `getTransferOutPage`, and
/// private WebSocket `TRANSFER_OUT_UPDATE`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TransferOut {
  /// Transfer-out record ID.
  id: TransferId,
  /// Sender user ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  user_id: Option<UserId>,
  /// Sender account ID.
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
  coin_id: CoinId,
  /// Transferred amount.
  amount: Decimal,
  /// Recipient account ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  receiver_account_id: Option<AccountId>,
  /// Recipient L2 public key.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_hex_data_empty_as_none"
    )
  )]
  receiver_l2_key: Option<HexData>,
  /// Client-defined transfer identifier.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_transfer_id: Option<ClientTransferId>,
  /// Whether this is a conditional transfer.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_condition_transfer: Option<bool>,
  /// Conditional fact registry address (`""` -> `None` when unused).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_evm_address_empty_as_none"
    )
  )]
  condition_fact_registry_address: Option<EvmAddress>,
  /// Conditional fact ERC-20 address (`""` -> `None` when unused).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_evm_address_empty_as_none"
    )
  )]
  condition_fact_erc20_address: Option<EvmAddress>,
  /// Conditional fact amount (`""` -> `None` when unused).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  condition_fact_amount: Option<Decimal>,
  /// Conditional transfer fact hex (`""` -> `None` when unused).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_hex_data_empty_as_none"
    )
  )]
  condition_fact: Option<HexData>,
  /// Transfer reason classification.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  transfer_reason: Option<TransferReason>,
  /// Signed L2 nonce.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  l2_nonce: Option<Nonce>,
  /// Signed L2 expiration timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_ts_ms_empty_as_none"
    )
  )]
  l2_expire_time: Option<TimestampMs>,
  /// Structured L2 signature components `(r, s, v)`.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  l2_signature: Option<L2Signature>,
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
  /// Transfer lifecycle status.
  status: TransferStatus,
  /// Corresponding transfer-in ID on the recipient account.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  receiver_transfer_in_id: Option<TransferId>,
  /// Linked collateral transaction ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  collateral_transaction_id: Option<TransactionId>,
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
  /// Censor timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_ts_ms_empty_as_none"
    )
  )]
  censor_time: Option<TimestampMs>,
  /// Censor failure code.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  censor_fail_code: Option<Utf8Bytes>,
  /// Censor failure reason.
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
  /// L2 rejection timestamp.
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
  /// L2 approval timestamp.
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

/// L2 withdrawal request payload for normal, fast, and cross-chain withdrawals (requires EIP-712
/// `WithdrawalParams` signature).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(attrs(
    inline,
    allow(
      clippy::too_many_arguments,
      reason = "edgeX V2 withdrawal wire payload has 8 required withdrawal and EIP-712 fields"
    )
  )),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WithdrawRequest {
  /// Source account ID.
  account_id: AccountId,
  /// Collateral coin ID (`"1000"` for USDC).
  coin_id: CoinId,
  /// Withdrawal amount in coin units.
  amount: Decimal,
  /// Destination EVM address (`ethAddress` / `toAddress`).
  #[cfg_attr(feature = "serde", serde(alias = "toAddress"))]
  eth_address: EvmAddress,
  /// Client-defined idempotency withdrawal ID.
  client_withdraw_id: ClientTransferId,
  /// EIP-712 signature nonce.
  l2_nonce: Nonce,
  /// EIP-712 expiration timestamp in Unix milliseconds.
  l2_expire_time: TimestampMs,
  /// EIP-712 L2 signature hex string.
  l2_signature: HexData,
  /// Optional withdrawal fee amount.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  fee: Option<Decimal>,
  /// Optional target EVM chain ID for cross-chain withdrawals.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_hex_u64_empty_as_none"
    )
  )]
  chain_id: Option<HexU64>,
  /// Optional delegated signer EVM address.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_evm_address_empty_as_none"
    )
  )]
  signer: Option<EvmAddress>,
  /// Optional upstream business type tag.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  extra_type: Option<Utf8Bytes>,
  /// Optional upstream business JSON metadata.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  extra_data_json: Option<Utf8Bytes>,
}

/// Deposit record delivered on private WebSocket `DEPOSIT_UPDATE` and deposit queries.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct DepositRecord {
  /// Deposit record ID.
  id: TransferId,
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
  /// Credited account ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  account_id: Option<AccountId>,
  /// Deposited coin ID.
  coin_id: CoinId,
  /// Deposited amount.
  amount: Decimal,
  /// Deposit lifecycle status.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  status: Option<TransferStatus>,
  /// Source EVM chain ID, if cross-chain.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_hex_u64_empty_as_none"
    )
  )]
  chain_id: Option<HexU64>,
  /// On-chain transaction hash, if present.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_hex_data_empty_as_none"
    )
  )]
  tx_hash: Option<HexData>,
  /// Linked collateral transaction ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  collateral_transaction_id: Option<TransactionId>,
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

/// Withdrawal record delivered on private WebSocket `WITHDRAW_UPDATE` and withdrawal queries.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WithdrawRecord {
  /// Withdrawal record ID.
  id: TransferId,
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
  /// Source account ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  account_id: Option<AccountId>,
  /// Withdrawn coin ID.
  coin_id: CoinId,
  /// Withdrawn amount.
  amount: Decimal,
  /// Withdrawal fee charged, if any.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_empty_as_none"
    )
  )]
  fee: Option<Decimal>,
  /// Destination EVM address.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_evm_address_empty_as_none"
    )
  )]
  eth_address: Option<EvmAddress>,
  /// Client-defined withdrawal identifier.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_withdraw_id: Option<ClientTransferId>,
  /// Withdrawal lifecycle status.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  status: Option<TransferStatus>,
  /// Target EVM chain ID, if cross-chain.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_hex_u64_empty_as_none"
    )
  )]
  chain_id: Option<HexU64>,
  /// On-chain payout transaction hash, if finalized.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_hex_data_empty_as_none"
    )
  )]
  tx_hash: Option<HexData>,
  /// Linked collateral transaction ID.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_id_empty_as_none"
    )
  )]
  collateral_transaction_id: Option<TransactionId>,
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
