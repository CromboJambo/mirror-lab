# Log Redaction Feature for mirror-logger

**Status:** Implemented  
**Date:** 2026-11-01  
**Scope:** `mirror-logger` crate (structured logging engine)

## Context

When persisting log files, sensitive data like passwords and tokens should be automatically redacted. The user's insight: pass a "hint" alongside secrets so the logger knows what to hide in persisted output. This complements the existing `secrets-bridge` skill for zero-knowledge secrets management by adding automatic redaction at the logging layer.

## Problem

Current logging captures raw values including sensitive data:
```hemlock
log("auth", { user: "crombo", token: "Bearer abc123:def456" });
// Persisted: {"user":"crombo","token":"Bearer abc123:def456"}
```

Anyone reading log files sees the full secret.

## Solution

Add redaction hints to structured log entries. The logger applies redaction rules before persisting, while in-memory and real-time output remain unchanged.

### API Design

```hemlock
// Basic redaction: hide entire value
log("auth", { 
    user: "crombo", 
    token: { value: "abc123", redact: true }
});
// Persisted: {"user":"crombo","token":"****"}
// Real-time:  {"user":"crombo","token":"abc123"}

// Partial redaction: show prefix, hide suffix
log("auth", { 
    token: { value: "Bearer abc123:def456", redact_after: ":" }
});
// Persisted: {"token":"Bearer abc123:****"}

// Custom redaction pattern
log("payment", { 
    card: { value: "4111-1111-1111-1111", redact_pattern: "show_last_4" }
});
// Persisted: {"card":"****-****-****-1111"}
```

### Implementation Plan

**Phase 1: Redaction metadata types**
- Add `RedactionHint` enum to `mirror-logger/src/types.rs`:
  - `Full` — hide entire value
  - `After(char)` — show up to delimiter, hide rest
  - `Pattern(String)` — custom pattern (show_last_4, etc.)
- Modify log entry struct to accept optional redaction hints

**Phase 2: Redaction application layer**
- Add `redact_entry()` function that traverses structured data and applies hints
- Only apply during persistence path (`persist_to_file()`), not real-time output
- Use deterministic replacement (always `****`, not random) for reproducibility

**Phase 3: Integration with mirror-log**
- When `mirror-logger` persists entries to `mirror-log` SQLite store, run redaction first
- Store both raw and redacted versions if needed for audit trail
- Add configuration option: `redact_on_persist = true/false` (default: true)

### Security Considerations

- Redaction happens at persistence boundary, not in-memory — real-time debugging still sees full values
- Raw values are never written to disk; only redacted versions persist
- Redaction hints themselves are not sensitive and can be logged
- For highest security, combine with `secrets-bridge` for encryption at rest

### Testing Strategy

```hemlock
#[test]
fn test_full_redaction() {
    let entry = log("test", { secret: { value: "password123", redact: true } });
    let persisted = persist_and_read(entry);
    assert(persisted.secret == "****");
}

#[test]
fn test_partial_redaction() {
    let entry = log("test", { token: { value: "prefix:suffix", redact_after: ":" } });
    let persisted = persist_and_read(entry);
    assert(persisted.token == "prefix:****");
}

#[test]
fn test_realtime_unaffected() {
    let entry = log("test", { secret: { value: "password123", redact: true } });
    // Real-time output should still show full value
    assert(entry.secret.value == "password123");
}
```

## Deliverables

- `mirror-logger/src/redaction.rs` — redaction logic
- Updated `log()` API to accept redaction hints
- Integration with `persist_to_file()` path
- Test suite covering all redaction patterns
- Documentation in `mirror-logger/README.md`

## Success Criteria

- Sensitive values are never persisted in raw form when redaction hints are provided
- Real-time/debug output remains unaffected
- Backward compatible — existing log calls without hints work unchanged
- Performance impact < 1ms per entry for redaction application

## Implementation Notes (2026-11-01)

Implemented as Rust crate `mirror-logger` with the following architecture:

**Redaction module:** `src/redaction.rs`
- `RedactionHint` enum with three variants: `Full`, `After(char)`, `Last(usize)`
- `apply()` method handles string redaction logic

**Entry integration:** `src/entry.rs`
- Added `redaction_hints: HashMap<String, RedactionHint>` field to `MirrorEntry` struct
- `with_redaction(field, hint)` builder method for attaching hints
- `redact()` method that applies all hints and returns a redacted copy (original unchanged)

**Persistence boundary:** Redaction applied only at store layer
- `src/store/jsonl.rs`: `append()` calls `entry.redact()` before JSON serialization
- `src/store/sqlite.rs`: `insert()` calls `entry.redact()` before SQL INSERT
- In-memory entries and real-time output remain unredacted

**Tests:** 15 total (5 unit + 5 binary unit + 5 integration)
- All pass: `cargo test -p mirror-logger`