//! Gmail IMAP integration for payment planning.
//!
//! Connects to Gmail via IMAP, searches for bill/payment emails, and extracts
//! relevant financial information for the planner.

use anyhow::{Context, Result};
use std::collections::HashSet;
use std::fs;

/// Gmail IMAP configuration
pub struct GmailConfig {
    pub email: String,
    pub app_password: String,
}

impl GmailConfig {
    /// Load config from environment variables or file
    pub fn load() -> Result<Self> {
        // Try environment variables first
        let email = std::env::var("GMAIL_EMAIL").or_else(|_| Self::read_config_field("email"))?;
        let app_password = std::env::var("GMAIL_APP_PASSWORD")
            .or_else(|_| Self::read_config_field("app_password"))?;

        Ok(Self {
            email,
            app_password,
        })
    }

    fn read_config_field(field: &str) -> Result<String> {
        let base_dirs =
            directories::BaseDirs::new().context("Could not determine base directories")?;
        let config_path = base_dirs
            .config_dir()
            .join("mirror-finance")
            .join("gmail.toml");

        if !config_path.exists() {
            return Err(anyhow::anyhow!(
                "Config file not found: {}",
                config_path.display()
            ));
        }

        let content = fs::read_to_string(&config_path).context(format!(
            "Could not read config file: {}",
            config_path.display()
        ))?;
        let config: toml::Value = content.parse().context("Invalid TOML in config")?;

        config
            .get(field)
            .and_then(|v| v.as_str())
            .map(String::from)
            .ok_or_else(|| anyhow::anyhow!("Field '{}' not found in config", field))
    }
}

/// Search for unread emails with bill-related subjects
pub fn find_bills(config: &GmailConfig) -> Result<Vec<String>> {
    // Connect to Gmail IMAP
    let domain = "imap.gmail.com";
    let tls = native_tls::TlsConnector::builder().build()?;
    let stream = imap::connect(("imap.gmail.com", 993), domain, &tls)?;

    // Login (handle the tuple error type)
    let mut session = stream
        .login(&config.email, &config.app_password)
        .map_err(|e| e.0)?;

    // Select INBOX
    session.select("INBOX")?;

    // Search for emails with bill-related keywords using raw IMAP commands
    let search_terms = ["bill", "invoice", "payment", "due"];
    let mut all_ids: HashSet<u32> = HashSet::new();

    for term in &search_terms {
        match session.run_command_and_read_response(format!("SEARCH SUBJECT {}", term)) {
            Ok(response) => {
                // Parse the response to extract message IDs
                let response_str = String::from_utf8_lossy(&response);
                for line in response_str.lines() {
                    if line.starts_with("* SEARCH") {
                        // This line contains the matching message IDs
                        let ids: Vec<&str> = line.split_whitespace().collect();
                        for id in ids.iter().skip(2) {
                            if !id.is_empty()
                                && *id != "OK"
                                && let Ok(id_num) = id.parse::<u32>()
                            {
                                all_ids.insert(id_num);
                            }
                        }
                    }
                }
            }
            Err(e) => {
                tracing::warn!("Failed to search for '{}': {}", term, e);
            }
        }
    }

    if all_ids.is_empty() {
        return Ok(Vec::new());
    }

    // Fetch headers of matching emails (limit to recent ones)
    let mut bills = Vec::new();
    let ids: Vec<u32> = all_ids.into_iter().collect();
    let recent_ids = &ids[ids.len().saturating_sub(10)..]; // Last 10 most recent

    for id in recent_ids {
        match session.run_command_and_read_response(format!(
            "FETCH {} BODY.PEEK[HEADER.FIELDS (SUBJECT FROM DATE)]",
            id
        )) {
            Ok(header_response) => {
                let header_str = String::from_utf8_lossy(&header_response);
                bills.push(format!("Message {}:\n{}", id, header_str));
            }
            Err(e) => {
                tracing::warn!("Failed to fetch email {}: {}", id, e);
            }
        }
    }

    Ok(bills)
}

/// Extract payment information from email body
// Not yet wired into the bill flow — kept for the upcoming extraction step.
#[allow(dead_code)]
pub fn extract_payment_info(body: &str) -> Option<(String, f64, String)> {
    // Look for amount patterns like "$123.45" or "£123.45"
    let re_amount = regex::Regex::new(r"[£$]\s*([0-9,]+\.[0-9]{2})").ok()?;

    if let Some(caps) = re_amount.captures(body) {
        let amount_str = caps[1].replace(",", "");
        if let Ok(amount) = amount_str.parse::<f64>() {
            // Try to find payee name (simplified - look for common patterns)
            let re_payee = regex::Regex::new(r"(?:from|payee|to)[:\s]+([A-Za-z\s&.,]+)").ok()?;
            if let Some(payee_caps) = re_payee.captures(body) {
                return Some((
                    payee_caps[1].trim().to_string(),
                    amount,
                    "pending".to_string(),
                ));
            }
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_payment_info() {
        let body = "Your bill from Electric Company is due. Amount: $150.50";
        let result = extract_payment_info(body);
        assert!(result.is_some());
        let (_payee, amount, status) = result.unwrap();
        assert_eq!(amount, 150.50);
        assert_eq!(status, "pending");
    }

    #[test]
    fn test_extract_payment_info_no_amount() {
        let body = "Your bill is due soon.";
        let result = extract_payment_info(body);
        assert!(result.is_none());
    }
}
