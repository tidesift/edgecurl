//! edgeX V2 environments, logical service hosts, EDGE Chain EIP-712 constants, transport HMAC
//! header names, and rate-limit / WebSocket timing defaults.

use vitrina::View;

/// Canonical edgeX V2 mainnet Perps REST API base URL (`/api/v2/public/*` and `/api/v2/private/*`).
pub const MAINNET_PERPS_REST_URL: &str = "https://edgex-prod-v2.edgex.exchange";

/// Canonical edgeX mainnet Unified Asset / Spot REST API base URL (`/api/v1/private/unified-asset/*`).
pub const MAINNET_SPOT_REST_URL: &str = "https://spot.edgex.exchange";

/// Canonical edgeX mainnet WebSocket base host (`wss://edgex-quote-prod-v2.edgex.exchange`).
pub const MAINNET_WS_BASE_URL: &str = "wss://edgex-quote-prod-v2.edgex.exchange";

/// Canonical edgeX mainnet Public WebSocket URL (`/api/v1/public/ws` — V2 intentionally retains
/// `/api/v1/` for WebSocket routes; `/api/v2/public/ws` returns HTTP `404`).
pub const MAINNET_PUBLIC_WS_URL: &str = "wss://edgex-quote-prod-v2.edgex.exchange/api/v1/public/ws";

/// Canonical edgeX mainnet Private WebSocket base URL (`/api/v1/private/ws`).
pub const MAINNET_PRIVATE_WS_URL: &str =
  "wss://edgex-quote-prod-v2.edgex.exchange/api/v1/private/ws";

/// Public WebSocket endpoint path (`/api/v1/public/ws`).
pub const PUBLIC_WS_PATH: &str = "/api/v1/public/ws";

/// Private WebSocket endpoint path (`/api/v1/private/ws`).
pub const PRIVATE_WS_PATH: &str = "/api/v1/private/ws";

/// Live EDGE Chain mainnet EIP-712 `chainId` (`"0xd0f"` = `3343`).
pub const MAINNET_CHAIN_ID: u64 = 3_343;

/// Live EDGE Chain mainnet EIP-712 verifying contract address (`MetaData.global.contractAddress`).
pub const MAINNET_VERIFYING_CONTRACT: &str = "0xeeb3fb05cca17745cbdf193a9b16537efb68fac8";

/// Canonical USDC collateral coin identifier on edgeX V2 mainnet (`"1000"`).
pub const MAINNET_COLLATERAL_COIN_ID: u64 = 1_000;

/// EIP-712 domain name used by edgeX V2 L2 operation signatures (`"EdgeX"`).
pub const EIP712_DOMAIN_NAME: &str = "EdgeX";

/// EIP-712 domain version used by edgeX V2 L2 operation signatures (`"1"`).
pub const EIP712_DOMAIN_VERSION: &str = "1";

/// HTTP header carrying the edgeX V2 API key (`X-edgeX-Api-Key`).
pub const API_KEY_HEADER: &str = "X-edgeX-Api-Key";

/// HTTP header carrying the edgeX V2 API passphrase (`X-edgeX-Passphrase`).
pub const PASSPHRASE_HEADER: &str = "X-edgeX-Passphrase";

/// HTTP header carrying the request signing timestamp in Unix milliseconds (`X-edgeX-Timestamp`).
pub const TIMESTAMP_HEADER: &str = "X-edgeX-Timestamp";

/// HTTP header carrying the lowercase hex HMAC-SHA256 transport signature (`X-edgeX-Signature`).
pub const SIGNATURE_HEADER: &str = "X-edgeX-Signature";

/// Standard HTTP `retry-after` backoff header emitted on HTTP `429` responses.
pub const RETRY_AFTER_HEADER: &str = "retry-after";

/// Default sliding-window REST rate-limit duration in milliseconds (`60_000` ms = 60 seconds).
pub const DEFAULT_RATE_LIMIT_WINDOW_MS: u64 = 60_000;

/// Default conservative per-minute REST weight budget (`1_200`).
pub const DEFAULT_REST_WEIGHT_LIMIT: u32 = 1_200;

/// Default L2 EIP-712 order signature expiry horizon in days (`14` days past the next full UTC
/// hour).
pub const DEFAULT_L2_EXPIRE_DAYS: u64 = 14;

/// Default client WebSocket ping interval in milliseconds (`20_000` ms).
pub const DEFAULT_WS_PING_INTERVAL_MS: u64 = 20_000;

/// Default client WebSocket pong timeout in milliseconds (`10_000` ms).
pub const DEFAULT_WS_PONG_TIMEOUT_MS: u64 = 10_000;

/// Target edgeX V2 deployment environment.
///
/// Official public V2 documentation publishes production mainnet hosts only; non-production or
/// private sandbox domains are supplied via `EndpointOptions` URL overrides.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, as_str(attrs(inline)), is(attrs(inline)))]
#[non_exhaustive]
pub enum Environment {
  /// Production EDGE Chain mainnet environment (`chainId = 3343`).
  #[default]
  #[view(str = "mainnet")]
  Mainnet,
}

impl Environment {
  /// Returns the canonical Perps V2 REST API base URL for this environment.
  #[inline]
  pub const fn perps_rest_url(self) -> &'static str {
    match self {
      Self::Mainnet => MAINNET_PERPS_REST_URL,
    }
  }

  /// Returns the canonical Unified Asset / Spot REST API base URL for this environment.
  #[inline]
  pub const fn spot_rest_url(self) -> &'static str {
    match self {
      Self::Mainnet => MAINNET_SPOT_REST_URL,
    }
  }

  /// Returns the canonical Public WebSocket URL (`/api/v1/public/ws`) for this environment.
  #[inline]
  pub const fn public_ws_url(self) -> &'static str {
    match self {
      Self::Mainnet => MAINNET_PUBLIC_WS_URL,
    }
  }

  /// Returns the canonical Private WebSocket base URL (`/api/v1/private/ws`) for this environment.
  #[inline]
  pub const fn private_ws_url(self) -> &'static str {
    match self {
      Self::Mainnet => MAINNET_PRIVATE_WS_URL,
    }
  }

  /// Returns the canonical EDGE Chain EIP-712 `chainId` for this environment.
  #[inline]
  pub const fn chain_id(self) -> u64 {
    match self {
      Self::Mainnet => MAINNET_CHAIN_ID,
    }
  }

  /// Returns the canonical EIP-712 verifying contract address for this environment.
  #[inline]
  pub const fn verifying_contract(self) -> &'static str {
    match self {
      Self::Mainnet => MAINNET_VERIFYING_CONTRACT,
    }
  }
}

impl core::fmt::Display for Environment {
  #[inline]
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    f.write_str(self.as_str())
  }
}

/// Logical edgeX V2 HTTP or WebSocket service host.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), is(attrs(inline)))]
#[non_exhaustive]
pub enum EndpointHost {
  /// Perps V2 REST host (`https://edgex-prod-v2.edgex.exchange`, `/api/v2/*`).
  #[view(str = "perps_rest")]
  PerpsRest,
  /// Unified Asset / Spot REST host (`https://spot.edgex.exchange`, `/api/v1/private/unified-asset/*`).
  #[view(str = "spot_rest")]
  SpotRest,
  /// Public market-data WebSocket host (`/api/v1/public/ws`).
  #[view(str = "public_ws")]
  PublicWs,
  /// Authenticated private account WebSocket host (`/api/v1/private/ws`).
  #[view(str = "private_ws")]
  PrivateWs,
}

impl EndpointHost {
  /// Returns `true` if this host uses a WebSocket scheme (`ws://` or `wss://`).
  #[inline]
  pub const fn is_websocket(self) -> bool {
    matches!(self, Self::PublicWs | Self::PrivateWs)
  }

  /// Returns the canonical official base URL for `env`.
  #[inline]
  pub const fn default_url(self, env: Environment) -> &'static str {
    match self {
      Self::PerpsRest => env.perps_rest_url(),
      Self::SpotRest => env.spot_rest_url(),
      Self::PublicWs => env.public_ws_url(),
      Self::PrivateWs => env.private_ws_url(),
    }
  }
}

impl core::fmt::Display for EndpointHost {
  #[inline]
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    f.write_str(self.as_str())
  }
}
