# Changelog

All notable changes to this crate are documented here. The project follows semantic versioning;
before 1.0, a minor bump (0.x to 0.y) signals a breaking change.

New entries go under `## Unreleased`. A release renames that section to `## X.Y.Z (YYYY-MM-DD)` and
opens a new, empty `## Unreleased` above it. `ci/changelog.sh` checks this structure on every pull
request, and `release.yml` publishes the released section as the GitHub Release notes.

## Unreleased

### Added

- Initialize the three-crate `edgecurl` workspace (`edgecurl-types`, `edgecurl-proto`, `edgecurl`) and CI workflows.
- Implement Layer 0 `edgecurl-types` wire models and `serde`/`strict-serde` codecs for edgeX V2 REST (public metadata, market data, funding, private account, order, transfer, and unified-asset APIs) and WebSocket v1 (`/api/v1/{public,private}/ws`), built directly on `packvec` (`ThinVec`, `Utf8Bytes`) and `vitrina::View`.
