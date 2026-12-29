# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- `mirror-log-mcp` crate: JSON-RPC 2.0 over stdio MCP server exposing observation operations
- Hybrid attention layer in crabjar-conductor (ADR-009)
- Comprehensive CI pipeline with reproducible build verification
- `mirror-finance` stub crate: segmentation and masking of known financial data
  (IMAP bill discovery, CSV statement parsing; budget/debt/portfolio commands are
  unwired scaffolding, marked in-place)
- Log redaction for `mirror-logger`: per-field `RedactionHint` applied before persist
  (spec: `specs/mirror-logger-log-redaction.md`)

### Changed
- Added LICENSE file (MIT)
- Standardized project structure for public presentation
- Track `Cargo.lock` in version control (the CI reproducible-build job requires a
  committed lockfile; untracked locks cause resolution drift across clones)
- Rewrote README from a contact/discussion stub into the project front page; replaced the
  stale July Turso-era `ROADME.md` (filename typo) with an evidence-based `ROADMAP.md`;
  archived five July phase-progress reports to `historical/`
- Crabjar-scoped specs moved to the crabjar repo (`3414c0a9`); terrarium experiment crates
  adopted crabjar-side as `terrarium/` (crabjar `41c562b`)

### Security
- Bumped workspace `rusqlite` pin 0.37 → 0.42; `libsqlite3-sys` resolves to 0.40.0,
  fixing RUSTSEC-2026-0459 (SQLite CVE-2026-119375) — this unblocked pesti's `cargo audit`
- Dependency bump sweep against `cargo audit` + GitHub Dependabot alerts: rustls
  0.23.42 → 0.23.49 (GHSA-w44r-93j7-qv28, GHSA-c8m5-c952-6cm4, GHSA-h2v8-394m-p7vv,
  GHSA-2mjx-qc3c-rqvc), rustls-webpki → 0.103.17 (RUSTSEC-2026-0382), rmcp 3.5.1 →
  3.17.1 (RUSTSEC-2026-0457/0461/0462), h2 → 0.4.21 (RUSTSEC-2026-0258), url → 2.5.9
  (RUSTSEC-2026-0592), serde_json → 1.0.157 (RUSTSEC-2026-0649/0650/0659),
  ws_stream_tungstenite → 0.15.1 (RUSTSEC-2026-0694). `cargo audit`: 15 vulnerabilities
  → 1. Remaining ruzstd 0.8.3 is dev-deps-only with the fix unreachable (ignored with
  justification in `.cargo/audit.toml`); lexical-core 0.7.6 sits at unsound-warning level
  via two nom 5 chains (imap, tokenizers) with no stable fix path — tracked, not ignored.
- Removed the inert `rustls-webpki = "0.103.13"` workspace pin: an unused workspace
  dependency never affects resolution, so it was security theater (flagged by cargo 1.101)

### Removed
- `mirror-voice` (TTS interface + piper-tts subcrate) moved out of the workspace to
  `~/projects/experiments/mirror-voice` — nice-to-have, not log-audit scope. Also removes
  the X11 link deps (tray-icon → libxdo) that CI build/test jobs could not satisfy.

### Fixed
- CI reproducible-build freshness gate: `cargo update --locked` re-resolves to the latest
  compatible versions and fails on any upstream release — replaced with a
  `cargo metadata --locked` consistency check (`ea07d330`)

## [0.1.0] - 2026-10-18

### Added
- Initial release of mirror-lab observation system
- `mirror-log` core library with attention-based observation scoring
- `labctl` CLI tool for declarative infrastructure management
- SQLite-based persistence layer with WAL mode support
