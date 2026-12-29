#[cfg(test)]
mod redaction_integration_tests {
    use mirror_logger::entry::MirrorEntry;
    use mirror_logger::redaction::RedactionHint;
    use mirror_logger::store::{JsonlStore, SqliteStore};
    use mirror_logger::tri::Tri;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn test_jsonl_redaction_persists_redacted() {
        let tmp = tempdir().unwrap();
        let path = tmp.path().join("test.log.jsonl");

        // Create entry with sensitive data and redaction hint
        // Redact after ":" to show "Bearer abc123:****"
        let entry = MirrorEntry::new("Auth attempt Bearer abc123:def456".to_string(), Tri::Pos)
            .with_reason("Token validated successfully".to_string())
            .with_redaction("input", RedactionHint::After(':'));

        // Persist to JSONL
        let mut store = JsonlStore::new(&path).unwrap();
        store.append(&entry).unwrap();

        // Read back and verify redaction was applied
        let content = fs::read_to_string(&path).unwrap();
        assert!(content.contains("Bearer abc123:****"));
        assert!(!content.contains("def456"));

        // Original entry still has raw value
        assert_eq!(entry.input, "Auth attempt Bearer abc123:def456");
    }

    #[test]
    fn test_sqlite_redaction_persists_redacted() {
        let tmp = tempdir().unwrap();
        let path = tmp.path().join("test.db");

        // Create entry with sensitive data and redaction hint
        let entry = MirrorEntry::new(
            "Payment with card 4111-1111-1111-1234".to_string(),
            Tri::Pos,
        )
        .with_redaction("input", RedactionHint::Last(4));

        // Persist to SQLite
        let store = SqliteStore::new(&path).unwrap();
        store.insert(&entry).unwrap();

        // Read back and verify redaction was applied
        let entries = store.get_all().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].input, "****1234");
        assert!(!entries[0].input.contains("4111-1111-1111-"));

        // Original entry still has raw value
        assert_eq!(entry.input, "Payment with card 4111-1111-1111-1234");
    }

    #[test]
    fn test_reason_redaction() {
        let tmp = tempdir().unwrap();
        let path = tmp.path().join("test.log.jsonl");

        // Create entry with sensitive reason
        let entry = MirrorEntry::new("API call".to_string(), Tri::Neg)
            .with_reason("Error: secret_key=abc123 not found".to_string())
            .with_redaction("reason", RedactionHint::After('='));

        // Persist to JSONL
        let mut store = JsonlStore::new(&path).unwrap();
        store.append(&entry).unwrap();

        // Read back and verify reason was redacted
        let content = fs::read_to_string(&path).unwrap();
        assert!(content.contains("Error: secret_key=****"));
        assert!(!content.contains("abc123"));
    }

    #[test]
    fn test_no_redaction_without_hint() {
        let tmp = tempdir().unwrap();
        let path = tmp.path().join("test.log.jsonl");

        // Create entry without redaction hint
        let entry = MirrorEntry::new("Auth with token Bearer abc123:def456".to_string(), Tri::Pos);

        // Persist to JSONL
        let mut store = JsonlStore::new(&path).unwrap();
        store.append(&entry).unwrap();

        // Read back and verify NO redaction was applied
        let content = fs::read_to_string(&path).unwrap();
        assert!(content.contains("Bearer abc123:def456"));
    }

    #[test]
    fn test_full_redaction() {
        let tmp = tempdir().unwrap();
        let path = tmp.path().join("test.log.jsonl");

        // Create entry with full redaction
        let entry = MirrorEntry::new("Password: hunter2".to_string(), Tri::Pos)
            .with_redaction("input", RedactionHint::Full);

        // Persist to JSONL
        let mut store = JsonlStore::new(&path).unwrap();
        store.append(&entry).unwrap();

        // Read back and verify full redaction
        let content = fs::read_to_string(&path).unwrap();
        assert!(content.contains("\"input\":\"****\""));
        assert!(!content.contains("hunter2"));
    }
}
