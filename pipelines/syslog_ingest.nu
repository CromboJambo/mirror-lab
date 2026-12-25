#!/usr/bin/env nu
# Syslog/journal ingestion — direct SQLite insert (no shell exec).
# Contract: the daemon executor passes "source\tpayload" via $env.MIRROR_PAYLOAD
# (see mirror-daemon/src/executor.rs) and requires this file to keep its .nu extension.

let db_path = if 'MIRROR_DB_PATH' in $env { $env.MIRROR_DB_PATH } else { "/var/lib/mirror-lab/mirror.db" }

# Bootstrap: sqlite3 CLI creates the file + table if missing — idempotent, and
# repairs a 0-byte stub in place (nu's `open` returns a plain string for those,
# which then fails "can't convert to database" downstream). Nu passes external
# args directly (no shell), so this is injection-safe.
sqlite3 $db_path "CREATE TABLE IF NOT EXISTS events (id INTEGER PRIMARY KEY AUTOINCREMENT, source TEXT NOT NULL, payload TEXT NOT NULL, created_at TEXT NOT NULL)"

# WAL mode is persistent per DB file: concurrent readers (mirror-query, sqlite3
# CLI checks) no longer block the per-event writer. Under delete mode the
# executor saw "database is locked" contention during ingest bursts.
sqlite3 $db_path "PRAGMA journal_mode=WAL;"

let raw = $env.MIRROR_PAYLOAD?
if $raw == null {
    print "syslog_ingest.nu: MIRROR_PAYLOAD not set"
    exit 1
}

let parts = ($raw | split row (char tab))
let source = ($parts.0 | str replace -a "'" "''")
# Re-join in case the log line itself contains tabs; double single-quotes for SQL literals.
let payload = (($parts | skip 1) | str join (char tab) | str replace -a "'" "''")

let db = open $db_path
# NOTE: plain concatenation, not $"..." interpolation — in nu every paren inside
# an interpolated string starts an embedded expression, which breaks on SQL parens.
let insert_sql = "INSERT INTO events (source, payload, created_at) VALUES ('" + $source + "', '" + $payload + "', datetime('now'))"
$db | query db $insert_sql | ignore