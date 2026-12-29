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
- Updated README with comprehensive documentation of architecture and components
- Added LICENSE file (MIT)
- Standardized project structure for public presentation
- Track `Cargo.lock` in version control (the CI reproducible-build job requires a
  committed lockfile; untracked locks cause resolution drift across clones)

### Security
- Bumped workspace `rusqlite` pin 0.37 → 0.42; `libsqlite3-sys` resolves to 0.40.0,
  fixing RUSTSEC-2026-0459 (SQLite CVE-2026-119375) — this unblocked pesti's `cargo audit`

### Removed
- `mirror-voice` (TTS interface + piper-tts subcrate) moved out of the workspace to
  `~/projects/experiments/mirror-voice` — nice-to-have, not log-audit scope. Also removes
  the X11 link deps (tray-icon → libxdo) that CI build/test jobs could not satisfy.

## [0.1.0] - 2026-10-18

### Added
- Initial release of mirror-lab observation system
- `mirror-log` core library with attention-based observation scoring
- `labctl` CLI tool for declarative infrastructure management
- SQLite-based persistence layer with WAL mode support
