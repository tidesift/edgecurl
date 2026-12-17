//! Zero-crypto edgeX V2 transport HMAC-SHA256 canonicalization (`X-edgeX-*` headers) and L2
//! EIP-712 operation signing seams (`LimitOrderParams`, `SetMarginPreferenceParams`,
//! `TransferParams`, `WithdrawalParams`, and Unified Asset dynamic typed data).
//!
//! No HMAC-SHA256, Keccak-256, or secp256k1 cryptographic primitives live in `edgecurl-proto`
//! Layer 1A. Callers implement [`EdgeXTransportSigner`] and [`EdgeXL2Signer`] over the exact
//! canonical messages and typed EIP-712 payloads constructed here.

use core::fmt::{self, Write as _};
#[cfg(feature = "serde")]
use std::collections::BTreeMap;
use std::{boxed::Box, string::String, vec::Vec};

use edgecurl_types::{
  AccountId, EvmAddress, HexData, MarginMode, Nonce, TimestampMs, TimestampSec, Utf8Bytes,
  rest::{meta::GlobalConfig, private::asset::Eip712TypedDataResponse},
};
#[cfg(feature = "serde")]
use serde::{
  Deserialize, Deserializer,
  de::{Error as DeError, MapAccess, SeqAccess, Visitor},
};
#[cfg(feature = "serde")]
use tidecurl_utils::JsonCodec;
use tidecurl_utils::{
  HttpMethod,
  base64::{Base64Alphabet, encode as base64_encode},
  utf8_from_string,
};
use vitrina::View;

use crate::{
  error::SigningError,
  network::{
    API_KEY_HEADER, DEFAULT_L2_EXPIRE_DAYS, EIP712_DOMAIN_NAME, EIP712_DOMAIN_VERSION,
    MAINNET_CHAIN_ID, MAINNET_VERIFYING_CONTRACT, PASSPHRASE_HEADER, PRIVATE_WS_PATH,
    SIGNATURE_HEADER, TIMESTAMP_HEADER,
  },
};

const HOUR_MS: i64 = 3_600_000;
const DAY_MS: i64 = 86_400_000;

/// Encodes an edgeX V2 `apiSecret` into the exact ASCII Base64 HMAC key required by edgeX
/// (`Base64StdEncode(apiSecret.as_bytes())`).
///
/// **Critical edgeX V2 quirk:** The HMAC-SHA256 key is the ASCII bytes of the **standard Base64
/// encoding** of `apiSecret`, NOT the raw `apiSecret` and NOT a Base64-decoded byte slice.
#[inline]
pub fn encode_hmac_secret_key(api_secret: &str) -> String {
  base64_encode(Base64Alphabet::Standard, api_secret.as_bytes())
}

/// Computes the canonical edgeX V2 `l2ExpireTime` (`next full UTC hour + 14 days`) from `now_ms`.
///
/// Use `.as_secs_trunc()` on the returned [`TimestampMs`] when populating EIP-712
/// `OrderBase.expirationTimestamp` (which is encoded in Unix seconds).
#[inline]
pub const fn default_l2_expire_time_ms(now_ms: i64) -> TimestampMs {
  let next_hour_ms = now_ms
    .div_euclid(HOUR_MS)
    .saturating_add(1)
    .saturating_mul(HOUR_MS);
  let horizon_ms = (DEFAULT_L2_EXPIRE_DAYS as i64).saturating_mul(DAY_MS);
  TimestampMs::new(next_hour_ms.saturating_add(horizon_ms))
}

/// Four-header edgeX V2 transport authentication bundle (`X-edgeX-{Api-Key,Passphrase,Timestamp,Signature}`).
///
/// The [`fmt::Debug`] implementation redacts `api_key`, `passphrase`, and `signature` so secrets
/// are never leaked to logs.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct TransportAuthHeaders {
  api_key: Utf8Bytes,
  passphrase: Utf8Bytes,
  timestamp: Utf8Bytes,
  signature: Utf8Bytes,
}

impl TransportAuthHeaders {
  /// Constructs a [`TransportAuthHeaders`] bundle.
  pub fn new(
    api_key: impl Into<Utf8Bytes>,
    passphrase: impl Into<Utf8Bytes>,
    timestamp: TimestampMs,
    signature: impl Into<Utf8Bytes>,
  ) -> Self {
    let mut ts = String::new();
    let _ = write!(ts, "{}", timestamp.as_millis());
    Self {
      api_key: api_key.into(),
      passphrase: passphrase.into(),
      timestamp: utf8_from_string(ts),
      signature: signature.into(),
    }
  }

  /// Returns the `X-edgeX-Api-Key` value.
  #[inline]
  pub fn api_key(&self) -> &str {
    self.api_key.as_str()
  }

  /// Returns the `X-edgeX-Passphrase` value.
  #[inline]
  pub fn passphrase(&self) -> &str {
    self.passphrase.as_str()
  }

  /// Returns the `X-edgeX-Timestamp` millisecond string.
  #[inline]
  pub fn timestamp(&self) -> &str {
    self.timestamp.as_str()
  }

  /// Returns the lowercase hexadecimal `X-edgeX-Signature` value.
  #[inline]
  pub fn signature(&self) -> &str {
    self.signature.as_str()
  }

  /// Returns all four `(header_name, header_value)` pairs ready to attach to an HTTP or
  /// WebSocket Upgrade request.
  #[inline]
  pub fn as_header_pairs(&self) -> [(&'static str, &str); 4] {
    [
      (API_KEY_HEADER, self.api_key.as_str()),
      (PASSPHRASE_HEADER, self.passphrase.as_str()),
      (TIMESTAMP_HEADER, self.timestamp.as_str()),
      (SIGNATURE_HEADER, self.signature.as_str()),
    ]
  }
}

impl fmt::Debug for TransportAuthHeaders {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_struct("TransportAuthHeaders")
      .field("api_key", &"[REDACTED]")
      .field("passphrase", &"[REDACTED]")
      .field("timestamp", &self.timestamp)
      .field("signature", &"[REDACTED]")
      .finish()
  }
}

/// Canonical edgeX V2 transport HMAC-SHA256 signing request passed to [`EdgeXTransportSigner`].
///
/// The canonical preimage is the direct concatenation `timestamp + UPPER_METHOD + request_uri +
/// sorted_params` with no delimiters between the four components.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TransportSignRequest {
  timestamp: TimestampMs,
  method: HttpMethod,
  request_uri: Utf8Bytes,
  sorted_params: Utf8Bytes,
  canonical_message: Utf8Bytes,
}

impl TransportSignRequest {
  /// Constructs a [`TransportSignRequest`] and precomputes the exact canonical HMAC preimage.
  pub fn new(
    timestamp: TimestampMs,
    method: HttpMethod,
    request_uri: impl Into<Utf8Bytes>,
    sorted_params: impl Into<Utf8Bytes>,
  ) -> Self {
    let request_uri = request_uri.into();
    let sorted_params = sorted_params.into();
    let mut msg =
      String::with_capacity(20 + method.as_str().len() + request_uri.len() + sorted_params.len());
    let _ = write!(
      msg,
      "{}{}{}{}",
      timestamp.as_millis(),
      method.as_str(),
      request_uri.as_str(),
      sorted_params.as_str()
    );
    Self {
      timestamp,
      method,
      request_uri,
      sorted_params,
      canonical_message: utf8_from_string(msg),
    }
  }

  /// Returns the request signing timestamp in Unix milliseconds.
  #[inline]
  pub const fn timestamp(&self) -> TimestampMs {
    self.timestamp
  }

  /// Returns the HTTP method (`GET` or `POST`).
  #[inline]
  pub const fn method(&self) -> HttpMethod {
    self.method
  }

  /// Returns the request URI path without query string (for example,
  /// `"/api/v2/private/account/getAccountAsset"`).
  #[inline]
  pub fn request_uri(&self) -> &str {
    self.request_uri.as_str()
  }

  /// Returns the sorted `k1=v1&k2=v2...` parameter suffix (empty if no parameters exist).
  #[inline]
  pub fn sorted_params(&self) -> &str {
    self.sorted_params.as_str()
  }

  /// Returns the exact UTF-8 canonical HMAC message
  /// (`timestamp + UPPER_METHOD + requestURI + sorted_kv_params`).
  #[inline]
  pub fn canonical_message(&self) -> &str {
    self.canonical_message.as_str()
  }

  /// Returns the exact canonical HMAC message bytes.
  #[inline]
  pub fn canonical_bytes(&self) -> &[u8] {
    self.canonical_message.as_bytes()
  }
}

/// Splits `path_and_query` into `(request_uri, sorted_kv_params)`, sorting query parameters
/// lexicographically by key (breaking ties by value).
pub fn split_and_sort_query_params(path_and_query: &str) -> (&str, String) {
  let Some((path, query)) = path_and_query.split_once('?') else {
    return (path_and_query, String::new());
  };
  if query.is_empty() {
    return (path, String::new());
  }
  let mut pairs: Vec<(&str, &str)> = query
    .split('&')
    .filter(|seg| !seg.is_empty())
    .map(|seg| seg.split_once('=').unwrap_or((seg, "")))
    .collect();
  pairs.sort_unstable();
  let mut out = String::with_capacity(query.len());
  for (idx, (k, v)) in pairs.into_iter().enumerate() {
    if idx > 0 {
      out.push('&');
    }
    out.push_str(k);
    out.push('=');
    out.push_str(v);
  }
  (path, out)
}

/// Builds a [`TransportSignRequest`] for a `GET` (or query-only) private REST endpoint.
pub fn build_transport_sign_request_get(
  timestamp: TimestampMs,
  method: HttpMethod,
  path_and_query: &str,
) -> TransportSignRequest {
  let (uri, sorted_params) = split_and_sort_query_params(path_and_query);
  TransportSignRequest::new(
    timestamp,
    method,
    Utf8Bytes::copy_from_str(uri),
    utf8_from_string(sorted_params),
  )
}

/// Builds the exact [`TransportSignRequest`] required for upgrading Private WebSocket
/// (`/api/v1/private/ws?accountId=<id>&timestamp=<ms>`).
pub fn build_private_ws_sign_request(
  account_id: AccountId,
  timestamp: TimestampMs,
) -> TransportSignRequest {
  let mut params = String::with_capacity(64);
  let _ = write!(
    params,
    "accountId={}&timestamp={}",
    account_id.get(),
    timestamp.as_millis()
  );
  TransportSignRequest::new(
    timestamp,
    HttpMethod::Get,
    Utf8Bytes::from_static(PRIVATE_WS_PATH),
    utf8_from_string(params),
  )
}

#[cfg(feature = "serde")]
#[derive(Debug, Clone, PartialEq, Eq)]
enum CanonicalJson {
  Null,
  Bool(bool),
  I64(i64),
  U64(u64),
  Str(String),
  Array(Vec<Self>),
  Object(BTreeMap<String, Self>),
}

#[cfg(feature = "serde")]
impl<'de> Deserialize<'de> for CanonicalJson {
  fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
    struct CanonicalVisitor;

    impl<'de> Visitor<'de> for CanonicalVisitor {
      type Value = CanonicalJson;

      fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a canonical edgeX JSON value")
      }

      fn visit_unit<E: DeError>(self) -> Result<Self::Value, E> {
        Ok(CanonicalJson::Null)
      }

      fn visit_none<E: DeError>(self) -> Result<Self::Value, E> {
        Ok(CanonicalJson::Null)
      }

      fn visit_bool<E: DeError>(self, v: bool) -> Result<Self::Value, E> {
        Ok(CanonicalJson::Bool(v))
      }

      fn visit_i64<E: DeError>(self, v: i64) -> Result<Self::Value, E> {
        Ok(CanonicalJson::I64(v))
      }

      fn visit_u64<E: DeError>(self, v: u64) -> Result<Self::Value, E> {
        Ok(CanonicalJson::U64(v))
      }

      fn visit_str<E: DeError>(self, v: &str) -> Result<Self::Value, E> {
        Ok(CanonicalJson::Str(String::from(v)))
      }

      fn visit_string<E: DeError>(self, v: String) -> Result<Self::Value, E> {
        Ok(CanonicalJson::Str(v))
      }

      fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut items = Vec::with_capacity(seq.size_hint().unwrap_or(0));
        while let Some(item) = seq.next_element()? {
          items.push(item);
        }
        Ok(CanonicalJson::Array(items))
      }

      fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut entries = BTreeMap::new();
        while let Some((k, v)) = map.next_entry::<String, CanonicalJson>()? {
          entries.insert(k, v);
        }
        Ok(CanonicalJson::Object(entries))
      }
    }

    deserializer.deserialize_any(CanonicalVisitor)
  }
}

#[cfg(feature = "serde")]
fn format_canonical_value(val: &CanonicalJson, out: &mut String) {
  match val {
    CanonicalJson::Null => {}
    CanonicalJson::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
    CanonicalJson::I64(n) => {
      let _ = write!(out, "{n}");
    }
    CanonicalJson::U64(n) => {
      let _ = write!(out, "{n}");
    }
    CanonicalJson::Str(s) => out.push_str(s),
    CanonicalJson::Array(items) => {
      for (idx, item) in items.iter().enumerate() {
        if idx > 0 {
          out.push('&');
        }
        format_canonical_value(item, out);
      }
    }
    CanonicalJson::Object(map) => {
      let mut first = true;
      for (k, v) in map {
        if matches!(v, CanonicalJson::Null) {
          continue;
        }
        if !first {
          out.push('&');
        }
        first = false;
        out.push_str(k);
        out.push('=');
        format_canonical_value(v, out);
      }
    }
  }
}

/// Flattens a JSON request body object into edgeX V2's sorted `k1=v1&k2=v2...` canonical POST
/// signing parameter string (feature-unification-proof via `BTreeMap`).
#[cfg(feature = "serde")]
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
pub fn canonicalize_post_body_params<C: JsonCodec>(
  body_bytes: &[u8],
  codec: &C,
) -> Result<String, SigningError> {
  if body_bytes.is_empty() {
    return Ok(String::new());
  }
  let parsed: CanonicalJson = codec.decode_slice(body_bytes)?;
  let CanonicalJson::Object(entries) = parsed else {
    return Err(SigningError::InvalidParameter(Utf8Bytes::from_static(
      "edgeX POST body must be a JSON object",
    )));
  };
  let mut out = String::with_capacity(body_bytes.len());
  format_canonical_value(&CanonicalJson::Object(entries), &mut out);
  Ok(out)
}

/// Builds a [`TransportSignRequest`] for a JSON `POST` private REST endpoint by sorting and
/// flattening `body_bytes` into edgeX's canonical `k1=v1&k2=v2...` parameter string.
#[cfg(feature = "serde")]
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
pub fn build_transport_sign_request_post<C: JsonCodec>(
  timestamp: TimestampMs,
  method: HttpMethod,
  path: &str,
  body_bytes: &[u8],
  codec: &C,
) -> Result<TransportSignRequest, SigningError> {
  let (uri, _) = split_and_sort_query_params(path);
  let sorted_params = canonicalize_post_body_params(body_bytes, codec)?;
  Ok(TransportSignRequest::new(
    timestamp,
    method,
    Utf8Bytes::copy_from_str(uri),
    utf8_from_string(sorted_params),
  ))
}

/// Zero-crypto external HMAC-SHA256 transport signer boundary for edgeX V2 private REST and
/// Private WebSocket endpoints.
///
/// Implementations MUST compute the HMAC-SHA256 key as
/// `encode_hmac_secret_key(api_secret).as_bytes()` and return the lowercase hexadecimal digest.
pub trait EdgeXTransportSigner {
  /// Returns the `X-edgeX-Api-Key` credential value.
  fn api_key(&self) -> &str;

  /// Returns the `X-edgeX-Passphrase` credential value.
  fn passphrase(&self) -> &str;

  /// Computes the lowercase hexadecimal HMAC-SHA256 signature over `request.canonical_bytes()`.
  fn sign_hmac_sha256(&self, request: &TransportSignRequest) -> Result<Utf8Bytes, SigningError>;
}

/// Signs `request` via `signer` and produces the four-header [`TransportAuthHeaders`] bundle.
pub fn sign_transport_request<S: EdgeXTransportSigner + ?Sized>(
  signer: &S,
  request: &TransportSignRequest,
) -> Result<TransportAuthHeaders, SigningError> {
  let sig = signer.sign_hmac_sha256(request)?;
  if sig.is_empty() {
    return Err(SigningError::SignerFailed(Utf8Bytes::from_static(
      "transport HMAC signer returned empty signature",
    )));
  }
  Ok(TransportAuthHeaders::new(
    Utf8Bytes::copy_from_str(signer.api_key()),
    Utf8Bytes::copy_from_str(signer.passphrase()),
    request.timestamp(),
    sig,
  ))
}

/// EDGE Chain EIP-712 domain separator parameters for edgeX V2 L2 operation signing.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct EdgeXEip712Domain {
  /// EIP-712 domain name (`"EdgeX"`).
  #[view(get(const = false))]
  name: Utf8Bytes,
  /// EIP-712 domain version (`"1"`).
  #[view(get(const = false))]
  version: Utf8Bytes,
  /// EDGE Chain EIP-712 `chainId` (`3343` on live mainnet).
  chain_id: u64,
  /// EIP-712 verifying contract address (`0xeeb3fb05cca17745cbdf193a9b16537efb68fac8` on mainnet).
  verifying_contract: EvmAddress,
}

impl EdgeXEip712Domain {
  /// Returns the canonical EDGE Chain mainnet EIP-712 domain (`chainId = 3343`,
  /// `verifyingContract = 0xeeb3fb05cca17745cbdf193a9b16537efb68fac8`).
  #[inline]
  pub fn mainnet() -> Self {
    Self {
      name: Utf8Bytes::from_static(EIP712_DOMAIN_NAME),
      version: Utf8Bytes::from_static(EIP712_DOMAIN_VERSION),
      chain_id: MAINNET_CHAIN_ID,
      verifying_contract: EvmAddress::from_static(MAINNET_VERIFYING_CONTRACT),
    }
  }

  /// Constructs an [`EdgeXEip712Domain`] from a live `getMetaData` [`GlobalConfig`], validating
  /// that both `effective_chain_id()` and `contract_address()` are present and valid.
  pub fn from_global_config(global: &GlobalConfig) -> Result<Self, SigningError> {
    let chain_id = global.effective_chain_id().ok_or_else(|| {
      SigningError::InvalidParameter(Utf8Bytes::from_static(
        "GlobalConfig is missing chainId / nativeChainId",
      ))
    })?;
    let contract = global.contract_address().ok_or_else(|| {
      SigningError::InvalidParameter(Utf8Bytes::from_static(
        "GlobalConfig is missing contractAddress",
      ))
    })?;
    if !contract.is_valid() {
      return Err(SigningError::InvalidEvmAddress(
        edgecurl_types::InvalidEvmAddressError::new(),
      ));
    }
    Ok(Self {
      name: Utf8Bytes::from_static(EIP712_DOMAIN_NAME),
      version: Utf8Bytes::from_static(EIP712_DOMAIN_VERSION),
      chain_id: chain_id.get(),
      verifying_contract: contract.clone(),
    })
  }
}

/// Nested EIP-712 `OrderBase(uint256 nonce, address signer, uint64 accountId, uint256 expirationTimestamp)`
/// header inside [`LimitOrderSignParams`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct OrderBaseParams {
  /// Deterministic EIP-712 order nonce.
  nonce: Nonce,
  /// Delegated trading signer EVM address (`0x`-prefixed).
  signer: EvmAddress,
  /// Owning edgeX trading account ID.
  account_id: AccountId,
  /// Order signature expiration timestamp in Unix **seconds**.
  expiration_timestamp: TimestampSec,
}

/// EIP-712 `LimitOrderParams` typed signing payload for `POST /api/v2/private/order/createOrder`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(
    const,
    attrs(
      inline,
      allow(
        clippy::too_many_arguments,
        reason = "EIP-712 LimitOrderParams struct has 9 canonical ABI fields"
      )
    )
  ),
  get(const, attrs(inline))
)]
pub struct LimitOrderSignParams {
  /// Nested `OrderBase` metadata.
  base: OrderBaseParams,
  /// Scaled synthetic (base) asset quantity (`int256`, scaled by `contract.resolution`).
  amount_synthetic: i128,
  /// Scaled collateral (quote) asset quantity (`int256`, scaled by `quoteCoin.resolution`).
  amount_collateral: i128,
  /// Scaled maximum fee (`uint256`, rounded **up**).
  amount_fee: u128,
  /// Synthetic asset ID (`uint64`).
  asset_id_synthetic: u64,
  /// Collateral asset ID (`uint64`).
  asset_id_collateral: u64,
  /// `true` when buying the synthetic asset (`OrderSide::Buy`), `false` when selling.
  is_buying_synthetic: bool,
  /// Parent order hash (`bytes32`, 32 zero bytes for root orders).
  parent_order_hash: HexData,
  /// Sub-order index (`uint256`, `0` for root orders).
  sub_order_index: u64,
}

/// EIP-712 `SetMarginPreferenceParams` typed signing payload for
/// `POST /api/v2/private/account/setMarginMode`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct SetMarginPreferenceSignParams {
  /// Target account ID (`uint64`).
  account_id: AccountId,
  /// Target contract / asset ID (`uint64`).
  asset_id: u64,
  /// Target margin mode (`uint8`: `0` = cross, `1` = isolated).
  margin_mode: MarginMode,
  /// EIP-712 signature nonce (`uint256`).
  nonce: Nonce,
  /// Delegated trading signer EVM address (`address`).
  signer: EvmAddress,
}

/// EIP-712 `TransferParams` typed signing payload for
/// `POST /api/v2/private/transfer/createTransferOut`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct TransferSignParams {
  /// Sender account ID (`uint64`).
  from: AccountId,
  /// Recipient account ID (`uint64`).
  to: AccountId,
  /// Collateral asset ID (`uint64`).
  asset_id: u64,
  /// Scaled transfer amount (`int256`).
  amount: i128,
  /// EIP-712 signature nonce (`uint256`).
  nonce: Nonce,
  /// Expiration deadline in Unix **seconds** (`uint256`).
  deadline: TimestampSec,
  /// Delegated signer EVM address (`address`).
  signer: EvmAddress,
}

/// EIP-712 `WithdrawalParams` typed signing payload for L2 withdrawals.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct WithdrawalSignParams {
  /// Source account ID (`uint64`).
  from: AccountId,
  /// Destination EVM address (`address`).
  to_address: EvmAddress,
  /// Scaled gross withdrawal amount (`int256`).
  amount: i128,
  /// Scaled withdrawal fee amount (`int256`).
  fee_amount: i128,
  /// EIP-712 signature nonce (`uint256`).
  nonce: Nonce,
  /// Expiration timestamp in Unix **seconds** (`uint256`).
  expiration_timestamp: TimestampSec,
  /// Delegated signer EVM address (`address`).
  signer: EvmAddress,
}

/// Discriminated EIP-712 typed-data payload passed across the [`EdgeXL2Signer`] boundary.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum Eip712SignPayload {
  /// `LimitOrderParams` (`POST /api/v2/private/order/createOrder`).
  LimitOrder(Box<LimitOrderSignParams>),
  /// `SetMarginPreferenceParams` (`POST /api/v2/private/account/setMarginMode`).
  SetMarginPreference(SetMarginPreferenceSignParams),
  /// `TransferParams` (`POST /api/v2/private/transfer/createTransferOut`).
  Transfer(TransferSignParams),
  /// `WithdrawalParams` (`POST /api/v2/private/transfer/create{Normal,Fast,Cross}Withdraw`).
  Withdrawal(WithdrawalSignParams),
  /// Server-supplied dynamic EIP-712 payload (`POST /api/v1/private/unified-asset/getEIP712Data`).
  Dynamic(Box<Eip712TypedDataResponse>),
}

impl Eip712SignPayload {
  /// Returns the EIP-712 primary struct type name for this signing payload.
  #[inline]
  pub fn primary_type(&self) -> &str {
    match self {
      Self::LimitOrder(_) => "LimitOrderParams",
      Self::SetMarginPreference(_) => "SetMarginPreferenceParams",
      Self::Transfer(_) => "TransferParams",
      Self::Withdrawal(_) => "WithdrawalParams",
      Self::Dynamic(dyn_data) => dyn_data.primary_type(),
    }
  }
}

/// Zero-crypto external secp256k1 EIP-712 signer boundary for edgeX V2 L2 operations.
pub trait EdgeXL2Signer {
  /// Returns the `0x`-prefixed EVM address corresponding to this L2 trading signer key.
  fn signer_address(&self) -> EvmAddress;

  /// Signs `payload` under `domain` using EIP-712 and returns the `0x`-prefixed hex signature.
  fn sign_eip712(
    &self,
    domain: &EdgeXEip712Domain,
    payload: &Eip712SignPayload,
  ) -> Result<HexData, SigningError>;
}

/// Validates `domain` and `signer` output, returning a verified `0x`-prefixed [`HexData`]
/// EIP-712 `l2Signature`.
pub fn sign_l2_payload<S: EdgeXL2Signer + ?Sized>(
  signer: &S,
  domain: &EdgeXEip712Domain,
  payload: &Eip712SignPayload,
) -> Result<HexData, SigningError> {
  if !domain.verifying_contract().is_valid() {
    return Err(SigningError::InvalidEvmAddress(
      edgecurl_types::InvalidEvmAddressError::new(),
    ));
  }
  let sig = signer.sign_eip712(domain, payload)?;
  if !sig.is_valid() {
    return Err(SigningError::InvalidHexData(
      edgecurl_types::InvalidHexDataError::new(),
    ));
  }
  Ok(sig)
}
