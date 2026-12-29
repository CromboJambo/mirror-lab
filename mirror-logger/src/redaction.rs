use serde::{Deserialize, Serialize};

/// Redaction hint for sensitive data in log entries.
/// Applied at persistence boundary — raw values remain in memory.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RedactionHint {
    /// Hide entire value
    Full,
    /// Show prefix up to delimiter, hide rest (e.g., "Bearer abc:****")
    After(char),
    /// Custom pattern: show last N characters
    Last(usize),
}

impl RedactionHint {
    /// Apply redaction to a string value
    pub fn apply(&self, value: &str) -> String {
        match self {
            RedactionHint::Full => "****".to_string(),
            RedactionHint::After(delim) => {
                if let Some(pos) = value.find(*delim) {
                    let prefix = &value[..=pos];
                    format!("{}****", prefix)
                } else {
                    "****".to_string()
                }
            }
            RedactionHint::Last(n) => {
                if value.len() <= *n {
                    value.to_string()
                } else {
                    let suffix = &value[value.len() - n..];
                    format!("****{}", suffix)
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_full_redaction() {
        let hint = RedactionHint::Full;
        assert_eq!(hint.apply("password123"), "****");
    }

    #[test]
    fn test_after_redaction() {
        let hint = RedactionHint::After(':');
        assert_eq!(hint.apply("Bearer abc:def"), "Bearer abc:****");
    }

    #[test]
    fn test_after_redaction_no_delimiter() {
        let hint = RedactionHint::After(':');
        assert_eq!(hint.apply("no-delimiter-here"), "****");
    }

    #[test]
    fn test_last_redaction() {
        let hint = RedactionHint::Last(4);
        assert_eq!(hint.apply("4111-1111-1111-1234"), "****1234");
    }

    #[test]
    fn test_last_redaction_short_string() {
        let hint = RedactionHint::Last(4);
        assert_eq!(hint.apply("abc"), "abc");
    }
}
