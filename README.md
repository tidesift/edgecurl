<div align="center">

<h1>edgecurl</h1>

[![GitHub][github-badge]][github-url]
[![Crates.io][crates-badge]][crates-url]
[![Docs.rs][docs-badge]][docs-url]
[![CI][ci-badge]][ci-url]
[![Coverage][codecov-badge]][codecov-url]
[![License][license-badge]](#license)

**A Sans-I/O edgeX API client family for Rust.**

Pure `no_std` wire data models, transport-blind V2 REST & WebSocket protocol and EDGE Chain EIP-712 / HMAC-SHA256 signing cores, pluggable HTTP & WebSocket drivers, and an optional CLI.

</div>

---

## Introduction

`edgecurl` splits edgeX's wire models and protocol logic from I/O using a flat three-crate Sans-I/O
workspace architecture covering perpetuals, stock & FX perps, unified asset/spot APIs, cursor pagination, and EDGE Chain V2 EIP-712 + HMAC-SHA256 authentication:

| Crate | Role |
|-------|------|
| [`edgecurl`] | Umbrella facade re-exporting `edgecurl-types` and `edgecurl-proto`, plus optional Layer 2 HTTP (`ureq`, `reqwest`) and WebSocket (`tungstenite`, `tokio-tungstenite`) clients built on `tidecurl-transport` |
| [`edgecurl-proto`] | Transport-blind Sans-I/O protocol core (endpoint resolution, typed V2 REST codecs, cursor pagination, rate-limit tracking, WS state machines, and EDGE Chain EIP-712 + HMAC-SHA256 signing) |
| [`edgecurl-types`] | Pure `no_std` wire data models and `serde` / `strict-serde` codecs for edgeX's REST and WebSocket APIs |

## Status

**Pre-release (`0.0.1`).** Under active development; the public API may change before `1.0`.

## MSRV

MSRV: **1.95** (Edition 2024). The MSRV may be raised in a minor release.

## License

`edgecurl` is under the terms of both the MIT license and the Apache License (Version 2.0).

See [LICENSE-APACHE](LICENSE-APACHE), [LICENSE-MIT](LICENSE-MIT) for details.

Copyright (c) 2026 TideSift Authors.

[`edgecurl`]: https://crates.io/crates/edgecurl
[`edgecurl-proto`]: https://crates.io/crates/edgecurl-proto
[`edgecurl-types`]: https://crates.io/crates/edgecurl-types
[github-badge]: https://img.shields.io/badge/github-tidesift%2Fedgecurl-881337?style=flat-square&logo=github&logoColor=FB7185&labelColor=1A0E13
[crates-badge]: https://img.shields.io/crates/v/edgecurl?style=flat-square&logo=rust&logoColor=FB7185&label=crates.io&labelColor=1A0E13&color=E11D48
[docs-badge]: https://img.shields.io/docsrs/edgecurl?style=flat-square&logo=docsdotrs&logoColor=FB7185&label=docs.rs&labelColor=1A0E13&color=BE123C
[ci-badge]: https://img.shields.io/github/actions/workflow/status/tidesift/edgecurl/ci.yml?branch=main&style=flat-square&logo=githubactions&logoColor=FB7185&label=ci&labelColor=1A0E13
[codecov-badge]: https://img.shields.io/codecov/c/github/tidesift/edgecurl?style=flat-square&logo=codecov&logoColor=F43F5E&label=coverage&labelColor=1A0E13
[license-badge]: https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-3F1D28?style=flat-square&labelColor=1A0E13

[github-url]: https://github.com/tidesift/edgecurl
[crates-url]: https://crates.io/crates/edgecurl
[docs-url]: https://docs.rs/edgecurl
[ci-url]: https://github.com/tidesift/edgecurl/actions/workflows/ci.yml
[codecov-url]: https://app.codecov.io/gh/tidesift/edgecurl
