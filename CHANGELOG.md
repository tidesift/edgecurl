# Changelog

All notable changes to this crate are documented here. The project follows semantic versioning;
before 1.0, a minor bump (0.x to 0.y) signals a breaking change.

New entries go under `## Unreleased`. A release renames that section to `## X.Y.Z (YYYY-MM-DD)` and
opens a new, empty `## Unreleased` above it. `ci/changelog.sh` checks this structure on every pull
request, and `release.yml` publishes the released section as the GitHub Release notes.

## Unreleased

### Fixed

- Align `edgecurl-types` wire models with live edgeX V2 mainnet REST and WebSocket payloads under `strict-serde`:
  - Add optional `MetaData::contract_display_aliases` (`contractDisplayAliases`) for `GET /api/v2/public/meta/getMetaData`.
  - Accept singular `oraclePriceSignedAssetId` and `oraclePriceSigner` aliases on `Contract` for WebSocket `metadata` pushes.
  - Add `LiquidityLevel` (`HIGH`, `MEDIUM`, `LOW`) and optional `Ticker::liquidity` for WebSocket `ticker` pushes on FX and stock contracts.
  - Add `ResponseCode::GatewayHeaderRequired` (`GATEWAY_HEADER_REQUIRED`) for structured error decoding on missing authentication header rejections.

### Breaking

- Preserve the full HTTP response across `SyncHttpClient` and `AsyncHttpClient` (`edgecurl::http`):
  - `execute`, `execute_with_codec`, `execute_signed`, and `execute_signed_with_codec` now return `Result<http::Response<Op::Response>, HttpClientError<T::Error>>` via `RawHttpResponse::decode_with` (call `.into_body()` for the decoded payload while retaining HTTP status, version, and response headers); `send_encoded` is unchanged.
  - `HttpClientError::Decode` now holds `FailedResponse<DecodeError>` (with `#[from]`) instead of a bare `DecodeError`, preserving HTTP status, version, headers (`Retry-After`, rate-limit headers), and raw body bytes on decode failures. Re-export `FailedResponse` from `edgecurl::http` and `edgecurl`.

### Added

- Initialize the three-crate `edgecurl` workspace (`edgecurl-types`, `edgecurl-proto`, `edgecurl`) and CI workflows.
- Implement Layer 0 `edgecurl-types` wire models and `serde`/`strict-serde` codecs for edgeX V2 REST (public metadata, market data, funding, private account, order, transfer, and unified-asset APIs) and WebSocket v1 (`/api/v1/{public,private}/ws`), built directly on `packvec` (`ThinVec`, `Utf8Bytes`) and `vitrina::View`.
- Implement Layer 1A `edgecurl-proto` on `tidecurl-utils` (`no_std` core + independent `alloc`/`std` tiers, `#![forbid(unsafe_code)]`) providing multi-host endpoint validation (`edgex-prod-v2`, `spot`, `/api/v1/{public,private}/ws`), zero-crypto HMAC-SHA256 transport canonicalization (`base64(apiSecret)` key helper, sorted query/POST params, `X-edgeX-*` headers) and L2 EIP-712 signing boundaries (`LimitOrderParams`, `SetMarginPreferenceParams`, `TransferParams`, `WithdrawalParams`, dynamic Unified Asset typed data), public/private/unified-asset REST `HttpOperation`s with `ResponseEnvelope<T>` decoding and cursor pagination, and Sans-I/O `WsPublicSession` (`L2BookState` snapshot/delta reconciliation) and `WsPrivateSession` (`content.version` ordering and `accountId == 0` quirk mitigation).
- Implement Layer 2 HTTP and WebSocket clients in `edgecurl` built on `tidecurl-transport` (`0.0.1`), gated behind optional features (`transport`, `ureq`, `reqwest`, `tungstenite`, `tokio-tungstenite`):
  - `edgecurl::http`: `SyncHttpClient<T>`, `AsyncHttpClient<T>`, `UreqHttpClient`, `ReqwestHttpClient`, `build_raw_request`, and `HttpClientError<E>` supporting multi-host Perps/Spot REST routing, automatic or per-call `EdgeXTransportSigner` HMAC-SHA256 signing, clock-offset adjustment, and redacted `X-edgeX-*` sensitive headers.
  - `edgecurl::ws`: `SyncWsPublicClient<T>`, `AsyncWsPublicClient<T>`, `SyncWsPrivateClient<T>`, `AsyncWsPrivateClient<T>`, concrete `Tungstenite*` / `TokioTungstenite*` aliases, `WsClientOptions`, `build_public_connect_options`, `build_private_connect_options`, and `WsClientError<E>` with automatic RFC 6455 and application Ping/Pong handling, signed Private WS HTTP Upgrade handshakes, and heartbeat reconnect signaling.
- Add live public wire integration tests (`edgecurl/tests/live_wire.rs`) covering all 9 public V2 REST operations and all 8 public WebSocket channels under `strict-serde` across sync (`ureq`, `tungstenite`) and async (`reqwest`, `tokio-tungstenite`) transports, an offline exhaustive operation-coverage guard (`edgecurl/tests/live_coverage_guard.rs`), sanitized offline live regression fixtures (`edgecurl/tests/live_fixtures.rs`), and the `.github/workflows/live-public.yml` workflow.
