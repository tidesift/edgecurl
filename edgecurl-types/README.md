<div align="center">

<h1>edgecurl-types</h1>

[![GitHub][github-badge]][github-url]
[![Crates.io][crates-badge]][crates-url]
[![Docs.rs][docs-badge]][docs-url]
[![CI][ci-badge]][ci-url]
[![Coverage][codecov-badge]][codecov-url]
[![License][license-badge]](#license)

**Pure `no_std` wire data models and `serde` codecs for edgeX.**

Typed models for edgeX's REST and WebSocket APIs with zero HTTP transport, I/O runtime, or cryptographic dependencies.

</div>

---

## What it is

`edgecurl-types` holds the pure Layer 0 wire data models for edgeX: strongly-typed identifiers, closed and open enumerations, lossless base-10 decimals, V2 REST envelopes and endpoints (perpetuals, stock/FX markets, funding, depth, orders, transfers, subaccounts), and WebSocket v1 frames.

The crate uses `#![forbid(unsafe_code)]`, supports `no_std` with independent `alloc` and `std`
tiers, and contains no sockets, HTTP client, async runtime, or signing dependencies.

## MSRV

MSRV: **1.95** (Edition 2024). The MSRV may be raised in a minor release.

## License

`edgecurl-types` is under the terms of both the MIT license and the Apache License (Version 2.0).

See [LICENSE-APACHE](../LICENSE-APACHE), [LICENSE-MIT](../LICENSE-MIT) for details.

Copyright (c) 2026 TideSift Authors.

[github-badge]: https://img.shields.io/badge/github-tidesift%2Fedgecurl-881337?style=flat-square&logo=github&logoColor=FB7185&labelColor=1A0E13
[crates-badge]: https://img.shields.io/crates/v/edgecurl-types?style=flat-square&logo=rust&logoColor=FB7185&label=crates.io&labelColor=1A0E13&color=E11D48
[docs-badge]: https://img.shields.io/docsrs/edgecurl-types?style=flat-square&logo=docsdotrs&logoColor=FB7185&label=docs.rs&labelColor=1A0E13&color=BE123C
[ci-badge]: https://img.shields.io/github/actions/workflow/status/tidesift/edgecurl/ci.yml?branch=main&style=flat-square&logo=githubactions&logoColor=FB7185&label=ci&labelColor=1A0E13
[codecov-badge]: https://img.shields.io/codecov/c/github/tidesift/edgecurl?style=flat-square&logo=codecov&logoColor=F43F5E&label=coverage&labelColor=1A0E13
[license-badge]: https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-3F1D28?style=flat-square&labelColor=1A0E13

[github-url]: https://github.com/tidesift/edgecurl
[crates-url]: https://crates.io/crates/edgecurl-types
[docs-url]: https://docs.rs/edgecurl-types
[ci-url]: https://github.com/tidesift/edgecurl/actions/workflows/ci.yml
[codecov-url]: https://app.codecov.io/gh/tidesift/edgecurl
