#!/usr/bin/env nu
# Syslog/journal ingestion — direct SQLite insert (no shell exec).
# Contract: the daemon executor passes "source\tpayload" via $env.MIRROR_PAYLOAD
# (see mirror-daemon/src/executor.rs) and requires this file to keep its .nu extension.

let db_path = if 'MIRROR_DB_PATH' in $env { $env.MIRROR_DB_PATH } else { "/var/lib/mirror-lab/mirror.db" }

# Bootstrap on fresh nodes: sqlite3 CLI creates the file + table in one step.
# Nu passes external-command args directly (no shell), so this is injection-safe.
if not ($db_path | path exists) {
    sqlite3 $db_path "CREATE TABLE IF NOT EXISTS events (id INTEGER PRIMARY KEY AUTOINCREMENT, source TEXT NOT NULL, payload TEXT NOT NULL, created_at TEXT NOT NULL)"
}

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
$db | query db "CREATE TABLE IF NOT EXISTS events (id INTEGER PRIMARY KEY AUTOINCREMENT, source TEXT NOT NULL, payload TEXT NOT NULL, created_at TEXT NOT NULL)" | ignore
# NOTE: plain concatenation, not $"..." interpolation — in nu every paren inside
# an interpolated string starts an embedded expression, which breaks on SQL parens.
let insert_sql = "INSERT INTO events (source, payload, created_at) VALUES ('" + $source + "', '" + $payload + "', datetime('now'))"
$db | query db $insert_sql | ignore