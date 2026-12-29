//! Bank statement CSV parser and bill pattern analyzer.
//!
//! Parses checking account CSV exports, identifies recurring payments,
//! and extracts bill payment patterns for the financial planner.

use anyhow::{Context, Result};
use chrono::NaiveDate;
use std::collections::HashMap;
use std::fs;

/// Parsed bank transaction
#[derive(Debug, Clone)]
pub struct Transaction {
    pub date: NaiveDate,
    pub description: String,
    pub amount: f64,
    // Parsed from statements but not yet consumed downstream.
    #[allow(dead_code)]
    pub check_number: Option<String>,
    #[allow(dead_code)]
    pub status: String,
}

/// Identified recurring bill pattern
#[derive(Debug, Clone)]
pub struct BillPattern {
    pub payee: String,
    pub average_amount: f64,
    pub frequency_days: i64,
    pub last_payment_date: NaiveDate,
    pub next_expected_date: Option<NaiveDate>,
    pub payment_count: usize,
}

/// Parse a CSV line into fields (handles quoted fields)
fn parse_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current_field = String::new();
    let mut in_quotes = false;
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let ch = chars[i];

        if in_quotes {
            if ch == '"' {
                // Check for escaped quote (")
                if i + 1 < chars.len() && chars[i + 1] == '"' {
                    current_field.push('"');
                    i += 2;
                    continue;
                } else {
                    in_quotes = false;
                    i += 1;
                    continue;
                }
            } else {
                current_field.push(ch);
                i += 1;
                continue;
            }
        }

        if ch == '"' {
            in_quotes = true;
            i += 1;
            continue;
        }

        if ch == ',' {
            fields.push(current_field.trim().to_string());
            current_field = String::new();
            i += 1;
            continue;
        }

        current_field.push(ch);
        i += 1;
    }

    // Add the last field
    if !current_field.is_empty() || !fields.is_empty() {
        fields.push(current_field.trim().to_string());
    }

    fields
}

/// Parse a bank statement CSV file into transactions
pub fn parse_csv(path: &str) -> Result<Vec<Transaction>> {
    let content = fs::read_to_string(path)
        .context(format!("Could not read bank statement file: {}", path))?;

    let mut transactions = Vec::new();
    let lines: Vec<&str> = content.lines().collect();

    if lines.is_empty() {
        return Ok(transactions);
    }

    // Skip header row
    for (i, line) in lines.iter().enumerate().skip(1) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let fields = parse_csv_line(trimmed);

        if fields.len() < 3 {
            tracing::warn!("Skipping malformed CSV line {}: {}", i, trimmed);
            continue;
        }

        // Extract fields
        let date_str = &fields[0];
        let description = &fields[1];
        let amount_str = &fields[2];

        // Parse date (MM/DD/YYYY format)
        let date = NaiveDate::parse_from_str(date_str, "%m/%d/%Y")
            .with_context(|| format!("Failed to parse date '{}' on line {}", date_str, i))?;

        // Parse amount (remove dollar signs and commas)
        let amount_clean = amount_str.replace("$", "").replace(",", "");
        let amount: f64 = amount_clean.parse().with_context(|| {
            format!(
                "Failed to parse amount '{}' for transaction on line {}",
                amount_str, i
            )
        })?;

        transactions.push(Transaction {
            date,
            description: description.to_string(),
            amount,
            check_number: None, // Simplified - not parsing check numbers
            status: "Posted".to_string(),
        });
    }

    Ok(transactions)
}

/// Analyze transactions to identify recurring bill patterns
pub fn identify_bills(transactions: &[Transaction]) -> Vec<BillPattern> {
    // Group transactions by payee (simplified - use first few words of description)
    let mut payee_payments: HashMap<String, Vec<&Transaction>> = HashMap::new();

    for tx in transactions {
        if tx.amount >= 0.0 {
            continue; // Skip deposits
        }

        // Extract payee name from description (simplified heuristic)
        let payee = extract_payee(&tx.description);
        if payee.is_empty() {
            continue;
        }

        payee_payments.entry(payee).or_default().push(tx);
    }

    // Identify recurring patterns (payments appearing 2+ times)
    let mut bills = Vec::new();

    for (payee, payments) in payee_payments {
        if payments.len() < 2 {
            continue;
        }

        // Sort by date
        let mut sorted_payments = payments.to_vec();
        sorted_payments.sort_by_key(|a| a.date);

        // Calculate average amount
        let total: f64 = sorted_payments.iter().map(|p| p.amount).sum();
        let average_amount = total / sorted_payments.len() as f64;

        // Estimate payment frequency (days between payments)
        let mut intervals = Vec::new();
        for i in 1..sorted_payments.len() {
            let days = (sorted_payments[i].date - sorted_payments[i - 1].date).num_days();
            if days > 0 {
                intervals.push(days);
            }
        }

        let frequency_days = if intervals.is_empty() {
            30
        } else {
            // Use median interval
            intervals.sort();
            intervals[intervals.len() / 2]
        };

        // Last payment date and next expected date
        let last_payment = sorted_payments.last().unwrap();
        let next_expected = last_payment.date + chrono::Duration::days(frequency_days);

        bills.push(BillPattern {
            payee,
            average_amount: -average_amount, // Make positive for display
            frequency_days,
            last_payment_date: last_payment.date,
            next_expected_date: Some(next_expected),
            payment_count: sorted_payments.len(),
        });
    }

    // Sort by amount (largest first)
    bills.sort_by(|a, b| b.average_amount.partial_cmp(&a.average_amount).unwrap());

    bills
}

/// Extract payee name from transaction description (simplified heuristic)
fn extract_payee(description: &str) -> String {
    let desc = description.trim();

    // Skip ATM withdrawals and fees
    if desc.starts_with("ATM WITHDRAWAL")
        || desc.starts_with("NON-WELLS FARGO ATM")
        || desc.starts_with("PURCHASE AUTHORIZED")
    {
        return String::new();
    }

    // Skip payroll deposits
    if desc.contains("PAYROLL") {
        return String::new();
    }

    // Skip transfers
    if desc.contains("TRANSFER TO") || desc.contains("TRANSFER FROM") {
        return String::new();
    }

    // For bill payments, extract the payee name
    if desc.starts_with("BILL PAY") {
        let parts: Vec<&str> = desc.split_whitespace().collect();
        if parts.len() > 2 {
            return parts[2].to_string();
        }
    }

    // For autopay, extract the payee name
    if desc.contains("AUTOPAY") {
        let parts: Vec<&str> = desc.split_whitespace().collect();
        if parts.len() > 1 {
            return parts[0].to_string();
        }
    }

    // For recurring payments, extract the payee name
    if desc.contains("RECURRING") {
        let parts: Vec<&str> = desc.split_whitespace().collect();
        if parts.len() > 2 {
            return parts[2].to_string();
        }
    }

    // Generic case: first word is often the payee
    let parts: Vec<&str> = desc.split_whitespace().collect();
    if !parts.is_empty() {
        return parts[0].to_string();
    }

    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_csv_basic() {
        // Create a temporary CSV file for testing
        let csv_content = "\"DATE\",\"DESCRIPTION\",\"AMOUNT\",\"CHECK #\",\"STATUS\"\n\"10/01/2026\",\"TEST PAYMENT\",\"-50.00\",\"\",\"Posted\"\n";

        let temp_dir = std::env::temp_dir();
        let temp_file = temp_dir.join("test_bank_statement.csv");
        fs::write(&temp_file, csv_content).expect("Failed to write temp CSV file");

        let transactions = parse_csv(temp_file.to_str().unwrap()).expect("Failed to parse CSV");

        assert_eq!(transactions.len(), 1);
        assert_eq!(transactions[0].amount, -50.00);
        assert_eq!(
            transactions[0].date,
            NaiveDate::from_ymd_opt(2026, 10, 1).unwrap()
        );

        fs::remove_file(&temp_file).expect("Failed to remove temp CSV file");
    }

    #[test]
    fn test_extract_payee_billpay() {
        let payee = extract_payee("BILL PAY EXAMPLE COMPANY RECURRING xxxxx123 ON 10-01");
        assert_eq!(payee, "EXAMPLE");
    }

    #[test]
    fn test_extract_payee_autopay() {
        let payee = extract_payee("CITI AUTOPAY PAYMENT 261009 DUSTIN J GROVER");
        assert_eq!(payee, "CITI");
    }
}
