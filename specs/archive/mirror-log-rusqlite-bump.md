# Spec: bump rusqlite 0.37 → 0.42 (unblock libsqlite3-sys security fix)

**Status:** Implemented (2026-12-29) — landed mirror-lab `148ba3ad`, pesti `112fc5b`;
RUSTSEC-2026-0459 cleared on both sides' `cargo audit`.

*Written 2026-12-29 from a pesti-side `cargo audit`. Self-contained: everything a
fresh session needs is below. The pesti half of this work waits on the mirror-log
half — see "Pest-side follow-up".*

## Why this exists (cross-repo blocker)

`cargo audit` on pesti (2026-12-29) found **RUSTSEC-2026-0459**: `libsqlite3-sys`
0.35.0 is vulnerable to SQLite CVE-2026-119375 (moderate, 6.8). Fix requires
**libsqlite3-sys ≥ 0.39**.

pesti cannot fix this alone:

- `libsqlite3-sys` declares `links = "sqlite3"` — Cargo permits exactly **one**
  version of a `links` package in the graph, so two rusqlite majors cannot coexist.
- pesti's `pesti-durable-objects` path-depends on this crate (`version = "0.1"`
  beside the path dep, added in pesti's crates.io Phase A surgery).
- Observed hard failure when pesti tried rusqlite 0.42 while mirror-log pinned
  ^0.37: `error: failed to select a version for libsqlite3-sys ... required by
  package rusqlite v0.37.0 ... which satisfies dependency of package mirror-log
  v0.1.9 (.../mirror-lab/mirror-log)`.

rusqlite ↔ libsqlite3-sys mapping (probed via crates.io, 2026-12-29):

| rusqlite | libsqlite3-sys | fixes RUSTSEC-2026-0459 (needs ≥0.39)? |
|----------|----------------|------------------------------------------|
| 0.37 (current) | ^0.35 → resolves 0.35.0 | no |
| 0.38 | ^0.36 | no |
| 0.40 | ^0.38 | no |
| **0.42** | **^0.40** | **yes — minimum fixing target** |
| 0.44 (latest) | ^0.41 | yes |

Target: **rusqlite 0.42** (minimum fix). 0.44 is acceptable if trivially clean.

## Current state (verified 2026-12-29)

- Pin location: **root `Cargo.toml` line ~57**:
  `rusqlite = { version = "0.37", features = ["bundled"] }` — mirror-log inherits
  via `rusqlite.workspace = true` (mirror-log/Cargo.toml line 15). Bump the root;
  keep the `bundled` feature.
- mirror-log version: **0.1.9** == published on crates.io. Post-fix release: 0.1.10.
- rusqlite API surface in mirror-log (grep inventory): `Connection`, `Result`,
  `params`, `Error` throughout; one `Error::QueryReturnedNoRows` match arm;
  **`rusqlite::ffi::ErrorCode::DatabaseLocked`** (db.rs area) — the `ffi` re-export
  is the most likely drift point across five pre-1.0 minors. 18 src files +
  tests/threshold_test.rs reference rusqlite.
- Toolchain: **no rust-toolchain.toml in this repo**; default rustc 1.97.1.
  rusqlite 0.42 MSRV = **1.89.0** → no toolchain blocker (verified via docs.rs).
- ⚠️ **Repo is dirty with concurrent WIP** at spec time: root `Cargo.toml`
  (members list: mirror-finance, crabjar paths), `mirror-log/Cargo.toml`,
  `mirror-daemon/src/daemon.rs`, `mirror-log-mcp/src/main.rs`, `.gitignore`.
  The rusqlite hunk does not overlap the members edit, but **stage deliberately**
  (`git add -p` or wait for the WIP to land) — never blanket-commit these files.

## Work plan

1. Inventory call sites: `grep -rn "rusqlite::" mirror-log/src/ mirror-log/tests/`
   — confirm the surface above hasn't drifted (concurrent sessions).
2. Bump root workspace pin: `rusqlite = { version = "0.42", features = ["bundled"] }`.
3. `cargo update && cargo check --workspace` — fix breakage; compiler-driven,
   expect minor churn at most. Preserve `DatabaseLocked` handling semantics
   (daemon syslog-ingest losslessness was just fixed in c2b5a82a — don't regress it).
4. `cargo test --workspace` + CI (`rust.yml`) green. The bundled feature rebuilds
   the SQLite amalgamation via C (~1–3 min) — normal, not a hang.
5. Release: bump mirror-log 0.1.9 → 0.1.10, publish per repo convention
   (`.github/workflows/` has only rust.yml — assume manual `cargo publish` unless
   told otherwise).

## Pest-side follow-up (separate session, after this lands)

In `~/projects/active/pesti` (note: at spec time main had 4 unpushed commits —
`36bde8d..bded982`; re-check `git status` / push state first):

```bash
# root Cargo.toml: rusqlite = { version = "0.37", ... } → "0.42" (line ~92)
cargo update
cargo check --workspace
cargo test -p pesti-state -p pesti-safetensors   # DB consumers
cargo test -p pesti-runner --lib                  # expect 287 passed / 2 ignored
cargo audit                                       # expect: 0 vulnerabilities (was 1)
```

durable-objects' mirror-log path dep needs no manifest change (`version = "0.1"`
is satisfied by 0.1.10; path deps read the local checkout regardless).

## Risks

- rusqlite is pre-1.0; 0.37→0.42 spans five minors — bounded by the call-site
  inventory above, but `ffi` usage is the watch item.
- Do **not** attempt a pesti-side-only fix: the `links = "sqlite3"` conflict is a
  hard graph error, not version-selection preference.
- Exposure while blocked: local state DB only (bundled SQLite, not network-exposed);
  advisory is moderate — this is hygiene, not an emergency.

## Done criteria

- [x] mirror-log builds + tests green on rusqlite 0.42 — local gates all green
      (clippy `--workspace --all-targets -D warnings`, `fmt --check`, test: 248 passed / 0 failed).
      Note: the GitHub CI workflow has pre-existing failures unrelated to this bump
      (chronically red since Oct 2026; workflow lacks X11 system deps mirror-voice needs) — tracked separately.
- [x] mirror-log version bumped to 0.1.10 locally; `cargo publish` deferred pending push decision
      (crabjar's git dep needs a GitHub push + tag to pick this up).
- [x] pesti-side bump verified; `cargo audit` reports **0 vulnerabilities** (2026-12-29:
      libsqlite3-sys 0.40.0, runner-lib 287/2, DB consumers green; 3 pre-existing
      unmaintained warnings remain — chrono et al., warning-category, not vulnerabilities)

## Landing notes (2026-12-29)

- rusqlite 0.37 → 0.42, libsqlite3-sys 0.35 → 0.40.0 (≥ 0.39 = RUSTSEC-2026-0459 fixed).
- The `ffi::ErrorCode` re-export survived unchanged — `log.rs:282` (DatabaseBusy|DatabaseLocked)
  and `ingress/db.rs:395` (ConstraintViolation) compiled as-is; c2b5a82a lossless-ingest semantics intact.
- Breakage NOT in the spec inventory: rusqlite 0.42 dropped `ToSql`/`FromSql` for `u64`/`usize`
  (SQLite is i64-only; prevents silent truncation). Fixed with boundary casts at 10 sites in
  mirror-logger/store/sqlite.rs, mirror-log/distillation.rs, mirror-guard/{gate,memory,retrieval}.rs.
  Rust-side types and DB schema unchanged.