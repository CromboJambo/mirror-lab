# mirror-lab

Transparent log audit infrastructure: append-only event storage, semantic chunking, and
local AI querying. The "supporting evidence" component of knowledge compression — it saves
context and semantic reasoning without leaking secrets or sensitive data, in exchange for
flattened understanding.

The design tension this repo exists to manage: **truth vs convenience**. Every time
something gets faster, cleaner, or easier to reuse, there is a risk of moving away from
truth. Detection ≠ authorization — knowing what happened does not grant the right to
change what happens.

## Crates

| Crate | Role |
|---|---|
| `mirror-log` | Append-only event log with semantic chunking and embeddings (published: 0.1.10) |
| `mirror-logger` | Structured logging engine; per-field redaction hints applied before persist |
| `mirror-kernel` | Decision records and kernel dispatch — produces reflections, not actions |
| `mirror-daemon` | File watcher + pipeline execution; the only action-capable component, gated |
| `mirror-query` | Local AI query CLI — decompression layer over mirror-log |
| `mirror-guard` | Trust layers, annealing, execution gate, provenance enforcement |
| `mirror-storage` | Storage abstraction trait + rusqlite adapter (early PoC, July 2026) |
| `mirror-wit` | WIT interface definitions + proc-macro support |
| `mirror-zsession` | CLI for listing and connecting to Zellij sessions via WebSocket |
| `mirror-log-mcp` | JSON-RPC 2.0 over stdio MCP server exposing observation operations |
| `mirror-finance` | Stub: segmentation/masking of known financial data (IMAP discovery, CSV parsing; budget/debt/portfolio commands are unwired scaffolding) |

## Status (verified 2026-12-29)

- **Tests:** 243 passing / 0 failing (`cargo test --workspace --all-targets`)
- **Lints:** clippy clean at `-D warnings` across all targets; rustfmt clean
- **CI:** five-job pipeline (fmt, clippy, build, test, reproducible-build). The
  freshness gate that raced crates.io releases was fixed in `ea07d330`; first green run
  pending confirmation on the pushed tree.
- **mirror-log 0.1.10** released in-tree (rusqlite 0.42 / RUSTSEC-2026-0459 fix);
  version tag and crates.io publish pending.

## Architectural constraints

These are non-negotiable and shape the code:

- **Append-only:** mirror-log never deletes or modifies logged events.
- **Detection vs action separation:** only `mirror-daemon` executes anything, and only
  through the execution gate — raw-data reference required, uncertainty surfaced below
  threshold, interruptibility (`Interrupted` is a valid outcome).
- **Every abstraction carries its own doubt:** derived outputs state what they might have
  missed, what assumptions they made, and how stale they are.
- **Provenance boundaries:** every merge or derived output gets an immutable provenance
  entry; changes require new entries, never silent overwrites.

## Not in scope

- Multi-agent orchestration → crabjar (consumes mirror-log as a dependency)
- Machine provisioning / infrastructure-as-code → home-lab
- LLM inference engine → pesti / llm-workspace
- Fleet monitoring → herdr

---

**Contact**: [projects@crombo.dev](mailto:projects@crombo.dev) · **Security**: [Private vulnerability reporting](https://github.com/CromboJambo/mirror-lab/security/advisories/new)

## Discussions

Discussions open when there is enough signal from users to justify the thread. If you have a use case that does not fit an issue, or want to explore a feature direction before committing to it, say so — that is how threads start.