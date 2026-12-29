//! Data models for mirror-finance.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct Transaction {
    pub id: String,
    pub account_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account_name: Option<String>,
    pub date: NaiveDate,
    pub amount: f64,
    pub category: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Budget {
    pub id: String,
    pub category: String,
    pub period: String, // weekly, monthly, yearly
    pub amount: f64,
    pub start_date: NaiveDate,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_date: Option<NaiveDate>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Investment {
    pub id: String,
    pub account_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account_name: Option<String>,
    pub symbol: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub quantity: f64,
    pub cost_basis: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_price: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Debt {
    pub id: String,
    pub name: String,
    pub balance: f64,
    pub interest_rate: f64, // annual rate as decimal (0.05 = 5%)
    pub minimum_payment: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payoff_date: Option<NaiveDate>,
    pub strategy: String, // avalanche, snowball
}

#[derive(Debug)]
pub struct Insight {
    // Persisted for provenance; not yet read back.
    #[allow(dead_code)]
    pub id: String,
    pub type_: String,
    pub content: String,
    #[allow(dead_code)]
    pub confidence: f64,
    #[allow(dead_code)]
    pub created_at: String,
}

/// Scaffold for the budgets command — not yet constructed.
#[derive(Debug)]
#[allow(dead_code)]
pub struct BudgetStatus {
    pub budget: Budget,
    pub spent: f64,
    pub remaining: f64,
    pub percentage_used: f64,
}

/// Scaffold for the debt command — not yet constructed.
#[derive(Debug)]
#[allow(dead_code)]
pub struct DebtSchedule {
    pub debt_id: String,
    pub name: String,
    pub monthly_payment: f64,
    pub payoff_months: i32,
    pub total_interest: f64,
}
