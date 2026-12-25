use async_trait::async_trait;
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::fs::File;
use std::hash::{Hash, Hasher};
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc::Sender;

use crate::daemon::EventPayload;
use crate::ingress::watcher::EventSource;
use mirror_guard::TrustScore;

/// Watches system log sources for service events.
///
/// Supports two backends:
/// - journalctl (systemd systems): polls `journalctl --since` with cursor tracking
/// - File watching (dinit/metalog, legacy syslog): tracks byte offsets per file
///
/// Sends an EventPayload for each new log line, with the source filename/unit
/// as metadata and content derived from parsing the line.
pub struct SyslogWatcher {
    sender: Sender<EventPayload>,
    /// Journal cursor (systemd) or map of path -> offset (file mode)
    journal_cursor: Arc<Mutex<Option<String>>>,
    file_positions: Arc<Mutex<HashMap<PathBuf, u64>>>,
    /// Log files to watch (empty = use journalctl)
    log_files: Vec<PathBuf>,
}

#[async_trait]
impl EventSource for SyslogWatcher {
    fn name(&self) -> &'static str {
        "syslog"
    }

    async fn poll(&self) -> Result<(), anyhow::Error> {
        let sender = self.sender.clone();
        let cursor = self.journal_cursor.clone();
        let positions = self.file_positions.clone();
        let log_files = self.log_files.clone();

        // Spawn blocking read task
        tokio::task::spawn_blocking(move || {
            if log_files.is_empty() {
                // journalctl mode: poll since last cursor
                let use_cursor = {
                    let mut c = cursor.lock().unwrap();
                    c.take()
                };

                // No `tail -N`: truncating a burst window silently skips the lines
                // before the cutoff, and the cursor then advances past them forever.
                // Backpressure (blocking_send) paces large batches instead of capping
                // them. short-iso-precise gives microsecond stamps for an exact cursor.
                let cmd = if let Some(cur) = use_cursor {
                    format!(
                        "journalctl --since '{}' -o short-iso-precise 2>/dev/null",
                        cur
                    )
                } else {
                    "journalctl --since '5 minutes ago' -o short-iso-precise 2>/dev/null"
                        .to_string()
                };

                let output = std::process::Command::new("sh")
                    .arg("-c")
                    .arg(&cmd)
                    .output();

                if let Ok(out) = output {
                    let text = String::from_utf8_lossy(&out.stdout);
                    let mut last_ts: Option<String> = None;
                    for line in text.lines() {
                        if line.is_empty() {
                            continue;
                        }
                        // journalctl prints this marker when a poll window has no
                        // entries. Ingesting it would fabricate an event every idle
                        // poll — and since all idle markers hash identically, they
                        // collapse to a single provenance row while the events table
                        // fills with noise.
                        if line.trim() == "-- No entries --" {
                            continue;
                        }
                        // Never ingest our own unit's output: every processed event
                        // logs a success line here, which the next poll would re-ingest
                        // — a self-feeding loop that grows the events table and
                        // action_requests without bound (unique reflection IDs mean
                        // unique hashes, so dedup can't save us).
                        if line.contains("mirror-daemon[") {
                            continue;
                        }
                        let mut hasher = DefaultHasher::new();
                        line.hash(&mut hasher);
                        let h = hasher.finish();
                        let source_event_id = format!("evt_journal_{}", h);

                        let payload = EventPayload {
                            // Pipeline name must match the on-disk file exactly —
                            // PipelineExecutor requires a .nu extension.
                            pipeline: "syslog_ingest.nu".to_string(),
                            payload: format!("journal\t{}", line.trim_end()),
                            attempts: 0,
                            source_event_id: Some(source_event_id),
                            // Telemetry layer (schema.sql id=5): auto-execute for
                            // daemon-confined ingestion; working (3) would pend forever.
                            trust_layer: 5,
                            confidence: TrustScore::new(0.8),
                            has_raw_data: true,
                            has_uncertainty: true,
                            // Ingestion is a bounded DB insert — interruptible by design.
                            can_interrupt: true,
                        };
                        // Backpressure instead of drop: blocking_send paces the batch
                        // to the executor's drain rate (poll() awaits this task, so no
                        // overlapping polls re-read via the None-cursor fallback).
                        // Only errors when the receiver is gone — consumer death.
                        if let Err(e) = sender.blocking_send(payload) {
                            eprintln!("[WARNING] Failed to enqueue journal event (channel closed?): {}", e);
                            break;
                        }
                        // Cursor tracks the last successfully enqueued line, not `now`:
                        // a drained batch can take seconds, and lines logged during the
                        // drain would otherwise be skipped forever. The precise stamp
                        // makes the inclusive --since boundary re-fetch at most
                        // same-microsecond lines (none in practice).
                        if let Some(ts) = line.split_whitespace().next() {
                            if ts.len() >= 19 && ts.starts_with("20") {
                                last_ts = Some(ts.to_string());
                            }
                        }
                    }

                    // Fallback cursor (nothing enqueued): now, in UTC Z form. The
                    // trailing Z matters: journalctl --since parses bare timestamps as
                    // LOCAL time, so a naive `date -u` string would point the cursor
                    // hours into the future (on non-UTC machines) and every later poll
                    // would return empty — silently starving ingestion.
                    let cursor_val = match last_ts {
                        Some(ts) => ts,
                        None => std::process::Command::new("date")
                            .arg("-u")
                            .arg("+%Y-%m-%dT%H:%M:%SZ")
                            .output()
                            .ok()
                            .and_then(|o| String::from_utf8(o.stdout).ok())
                            .unwrap_or_default(),
                    };
                    *cursor.lock().unwrap() = Some(cursor_val.trim().to_string());
                }
            } else {
                // File watching mode (original behavior)
                for path in &log_files {
                    let offset = positions.lock().unwrap().get(path).copied().unwrap_or(0);

                    let file = match File::open(path) {
                        Ok(f) => f,
                        Err(_) => continue,
                    };

                    let mut reader = BufReader::new(file);
                    if reader.seek(SeekFrom::Start(offset)).is_err() {
                        continue;
                    }

                    let mut line_buf = String::new();
                    loop {
                        line_buf.clear();
                        match reader.read_line(&mut line_buf) {
                            Ok(0) => break,
                            Ok(_) => {
                                let line_text = line_buf.trim_end().to_string();
                                if line_text.is_empty() {
                                    continue;
                                }

                                let mut hasher = DefaultHasher::new();
                                line_text.hash(&mut hasher);
                                let h = hasher.finish();
                                let source_event_id = format!("evt_file_{}_{}", path.display(), h);

                                let payload = EventPayload {
                                    // Pipeline name must match the on-disk file exactly —
                                    // PipelineExecutor requires a .nu extension.
                                    pipeline: "syslog_ingest.nu".to_string(),
                                    payload: format!("{}\t{}", path.display(), line_text),
                                    attempts: 0,
                                    source_event_id: Some(source_event_id),
                                    // Telemetry layer (schema.sql id=5): auto-execute for
                                    // daemon-confined ingestion; working (3) would pend forever.
                                    trust_layer: 5,
                                    confidence: TrustScore::new(0.8),
                                    has_raw_data: true,
                                    has_uncertainty: true,
                                    // Ingestion is a bounded DB insert — interruptible by design.
                                    can_interrupt: true,
                                };

                                if let Err(e) = sender.blocking_send(payload) {
                                    eprintln!("[WARNING] Failed to enqueue syslog event (channel closed?): {}", e);
                                    break;
                                }
                            }
                            Err(_) => break,
                        }
                    }

                    let pos = reader.stream_position().unwrap_or(offset);
                    drop(reader);
                    positions.lock().unwrap().insert(path.clone(), pos);
                }
            }
        })
        .await?;

        Ok(())
    }
}

impl SyslogWatcher {
    /// Create watcher for systemd journal (no file args)
    pub fn new_journal(sender: Sender<EventPayload>) -> Self {
        // Initialize cursor to 5 minutes ago so we don't miss recent events
        let now = std::process::Command::new("date")
            .arg("-u")
            .arg("+%Y-%m-%dT%H:%M:%S")
            .output()
            .ok()
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .unwrap_or_default();

        Self {
            sender,
            journal_cursor: Arc::new(Mutex::new(Some(now.trim().to_string()))),
            file_positions: Arc::new(Mutex::new(HashMap::new())),
            log_files: vec![],
        }
    }

    /// Create watcher for specific log files (dinit/metalog)
    pub fn new(sender: Sender<EventPayload>, log_files: Vec<PathBuf>) -> Self {
        let mut positions = HashMap::new();
        for path in &log_files {
            let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
            positions.insert(path.clone(), size);
        }

        Self {
            sender,
            journal_cursor: Arc::new(Mutex::new(None)),
            file_positions: Arc::new(Mutex::new(positions)),
            log_files,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::write;
    use tempfile::TempDir;

    #[test]
    fn test_syslog_watcher_creation() {
        let tmp = TempDir::new().unwrap();
        let log_path = tmp.path().join("test.log");
        write(&log_path, "").unwrap();

        let (tx, _rx) = tokio::sync::mpsc::channel(10);
        let watcher = SyslogWatcher::new(tx, vec![log_path]);
        assert_eq!(watcher.name(), "syslog");
    }

    #[test]
    fn test_journal_watcher_creation() {
        let (tx, _rx) = tokio::sync::mpsc::channel(10);
        let watcher = SyslogWatcher::new_journal(tx);
        assert_eq!(watcher.name(), "syslog");
    }
}
