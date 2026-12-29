# Roadmap

Verified 2026-12-29 against code, tests, and git history. Completed work lives in
CHANGELOG.md (one line + commit refs below); this file tracks what is next and what is
known-broken. The previous roadmap (July 2026, Turso migration plan) is archived at
`historical/ROADME-turso-roadmap-2026-07.md`.

## Current engineering focus

1. **Release cycle completion** — mirror-log 0.1.10 is released in-tree but has no
   version tag (none exist locally or on the remote) and publish status is unconfirmed.
   crabjar-conductor consumes mirror-log via git dependency; it only picks up fixes once
   tags exist. Tag `v0.1.10`, push the tag, then `cargo publish`.
2. **First green CI run** — the 2026-12-29 push came back 4/5 green (test, fmt, build,
   reproducible-build ✓); clippy failed solely on toolchain drift (CI `@stable` = 1.101,
   local = 1.97). Both offending lints are fixed and verified under a locally installed
   1.101 parity toolchain; the next push should be 5/5. Then stop treating CI as
   chronically red.
3. **Dependabot** — open cargo-group PR (rustls 0.23.42 → 0.23.49); review and merge
   through the normal gate.

## Known issues / failure modes

- **No version tags anywhere.** `git tag -l` and `git ls-remote --tags` are both empty.
  Any git-dependency consumer is floating or pinned to commits — fragile for security
  fixes (see RUSTSEC-2026-0459, which needed a coordinated bump across mirror-lab and pesti).
- **state-docs/mirror-log-state.md is stale** (generated 2026-08-29): predates the
  rusqlite bump, log redaction, and mirror-voice removal. Regenerate before trusting it.
- **AGENTS.md structure tree is stale**: still lists mirror-voice (moved to
  `~/projects/experiments/`), the crabjar/ scratchpad (moved crabjar-side as `terrarium/`),
  and omits mirror-finance, mirror-storage, mirror-log-mcp. Protected file — manual edit.
- **7 of 11 crates have no `description` in their manifests** (mirror-logger,
  mirror-kernel, mirror-daemon, mirror-wit, mirror-storage, mirror-log-mcp,
  mirror-finance) — a metadata gap for anything published to crates.io.
- **specs/workspace-refactor-public-presentation.md** has been Draft since 2026-10-18
  with unchecked boxes across a 23-repo scope. Confirm it is still alive or archive it;
  stalled meta-specs rot silently.
- **Toolchain drift between local and CI**: local stable is 1.97.1 (July 2026); CI runs
  `@stable` (1.101 as of 2026-12-29). Newer clippy lints the tree differently — this broke
  the clippy job on the first post-fix push (`chunks_exact_to_as_chunks`, fixed at both
  sites in `4dce4de3`). A parity toolchain is installed locally (`cargo +1.101 ...`) for
  pre-push checks; longer-term: `rustup update stable` or a pinned `rust-toolchain.toml`.
- **Unused-dependency warnings** (new cargo 1.101 lint, warning-level, not CI-blocking):
  the root workspace declares crossterm, ignore, mirror-log, ratatui, and rustls-webpki
  that no member consumes; mirror-daemon (notify), mirror-guard (anyhow, async-trait,
  clap), and mirror-finance (serde_json, thiserror) carry unused deps. Cleanup candidates.

## Parked (direction unconfirmed)

- **Turso/libSQL storage migration** — the July 2026 roadmap's central direction.
  `mirror-storage` exists as a workspace member with an early Storage-trait PoC
  (`src/lib.rs`, `src/adapters.rs`), but there has been no activity on it since July and
  the rusqlite path is now security-current (0.42). Decision needed: resume, formally
  park, or remove the crate. Until then it is listed but not planned.

## Recently completed

- Log redaction for mirror-logger — `fb6b7326`, lint follow-up `8842dcb2`
- mirror-finance stub (segmentation/masking; scaffolding marked in-place) — `50ccb819`
- rusqlite 0.37 → 0.42, RUSTSEC-2026-0459 cleared (mirror-lab + pesti) — `148ba3ad`
- mirror-log v0.1.10 released in-tree — `69253abe`
- mirror-voice moved out to experiments; CI X11 link gap eliminated — `2e392c00`
- CI freshness gate fixed (was racing crates.io releases) — `ea07d330`
- Crabjar-scoped specs moved to crabjar repo; terrarium crates adopted crabjar-side —
  `3414c0a9` (crabjar `41c562b`)
- Syslog ingest lossless under burst + execution-gate end-to-end — `ead6203f`, `4f4a70b3`