use crate::redaction::RedactionHint;
use crate::tri::Tri;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MirrorEntry {
    pub id: u64,
    pub input: String,
    pub state: Tri,
    pub reason: Option<String>,
    pub timestamp: u64,
    pub tags: Vec<String>,
    pub parent: Option<u64>,
    #[serde(default)]
    pub redaction_hints: std::collections::HashMap<String, RedactionHint>,
}

impl MirrorEntry {
    pub fn new(input: String, state: Tri) -> Self {
        Self {
            id: 0, // Will be set by store
            input,
            state,
            reason: None,
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
            tags: Vec::new(),
            parent: None,
            redaction_hints: std::collections::HashMap::new(),
        }
    }

    pub fn with_reason(mut self, reason: String) -> Self {
        self.reason = Some(reason);
        self
    }

    pub fn with_parent(mut self, parent: u64) -> Self {
        self.parent = Some(parent);
        self
    }

    pub fn with_tag(mut self, tag: String) -> Self {
        self.tags.push(tag);
        self
    }

    /// Set redaction hint for a field. Field names: "input", "reason".
    // Lib API used by integration tests; the bin target recompiles this
    // module tree and never calls it (mirror-logger dual-target quirk).
    #[allow(dead_code)]
    pub fn with_redaction(mut self, field: &str, hint: RedactionHint) -> Self {
        self.redaction_hints.insert(field.to_string(), hint);
        self
    }

    /// Apply redaction hints and return a redacted copy for persistence.
    /// Original entry retains raw values.
    pub fn redact(&self) -> MirrorEntry {
        let mut redacted = self.clone();

        if let Some(hint) = self.redaction_hints.get("input") {
            redacted.input = hint.apply(&self.input);
        }

        if let Some(hint) = self.redaction_hints.get("reason")
            && let Some(reason) = &self.reason
        {
            redacted.reason = Some(hint.apply(reason));
        }

        // Clear hints on redacted copy — they've been applied
        redacted.redaction_hints.clear();

        redacted
    }
}
