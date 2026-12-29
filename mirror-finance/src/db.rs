//! Database layer for mirror-finance.
//!
//! Uses SQLite with an append-friendly design. All writes are explicit;
//! reads are optimized for analysis queries.

use anyhow::{Context, Result};
use chrono::NaiveDate;
use rusqlite::{Connection, OptionalExtension, params};
use std::path::Path;

use crate::models::*;

pub fn open_db(path: &Path) -> Result<Connection> {
    let conn = Connection::open(path).context("Failed to open database")?;
    conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;")?;
    Ok(conn)
}

pub fn init_schema(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "
CREATE TABLE IF NOT EXISTS accounts (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    type TEXT NOT NULL CHECK(type IN ('checking', 'savings', 'credit', 'investment', 'loan')),
    balance REAL DEFAULT 0.0,
    created_at TEXT DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS transactions (
    id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL REFERENCES accounts(id),
    date TEXT NOT NULL,
    amount REAL NOT NULL,
    category TEXT NOT NULL,
    description TEXT,
    created_at TEXT DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_transactions_account ON transactions(account_id);
CREATE INDEX IF NOT EXISTS idx_transactions_date ON transactions(date);
CREATE INDEX IF NOT EXISTS idx_transactions_category ON transactions(category);

CREATE TABLE IF NOT EXISTS budgets (
    id TEXT PRIMARY KEY,
    category TEXT NOT NULL,
    period TEXT NOT NULL CHECK(period IN ('weekly', 'monthly', 'yearly')),
    amount REAL NOT NULL,
    start_date TEXT NOT NULL,
    end_date TEXT,
    created_at TEXT DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS budget_spending (
    id TEXT PRIMARY KEY,
    budget_id TEXT NOT NULL REFERENCES budgets(id),
    period_start TEXT NOT NULL,
    amount REAL NOT NULL,
    calculated_at TEXT DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_budget_spending_budget ON budget_spending(budget_id);

CREATE TABLE IF NOT EXISTS investments (
    id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL REFERENCES accounts(id),
    symbol TEXT NOT NULL,
    name TEXT,
    quantity REAL NOT NULL,
    cost_basis REAL NOT NULL,
    current_price REAL,
    updated_at TEXT DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_investments_account ON investments(account_id);
CREATE INDEX IF NOT EXISTS idx_investments_symbol ON investments(symbol);

CREATE TABLE IF NOT EXISTS debts (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    balance REAL NOT NULL,
    interest_rate REAL NOT NULL,
    minimum_payment REAL NOT NULL,
    payoff_date TEXT,
    strategy TEXT DEFAULT 'avalanche',
    created_at TEXT DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS debt_payments (
    id TEXT PRIMARY KEY,
    debt_id TEXT NOT NULL REFERENCES debts(id),
    date TEXT NOT NULL,
    amount REAL NOT NULL,
    principal REAL,
    interest REAL,
    created_at TEXT DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_debt_payments_debt ON debt_payments(debt_id);

CREATE TABLE IF NOT EXISTS insights (
    id TEXT PRIMARY KEY,
    type TEXT NOT NULL,
    content TEXT NOT NULL,
    confidence REAL DEFAULT 1.0,
    created_at TEXT DEFAULT CURRENT_TIMESTAMP,
    acknowledged INTEGER DEFAULT 0
);
",
    )?;
    Ok(())
}

// Account operations
pub fn get_or_create_account(conn: &Connection, name: &str, account_type: &str) -> Result<String> {
    let existing = conn
        .query_row(
            "SELECT id FROM accounts WHERE name = ?1 AND type = ?2",
            params![name, account_type],
            |row| row.get::<_, String>(0),
        )
        .optional()?;

    if let Some(id) = existing {
        return Ok(id);
    }

    let id = uuid::Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO accounts (id, name, type) VALUES (?1, ?2, ?3)",
        params![id, name, account_type],
    )?;
    Ok(id)
}

pub fn update_account_balance(conn: &Connection, id: &str, balance: f64) -> Result<()> {
    conn.execute(
        "UPDATE accounts SET balance = ?1 WHERE id = ?2",
        params![balance, id],
    )?;
    Ok(())
}

// Transaction operations
pub fn insert_transaction(conn: &Connection, tx: Transaction) -> Result<String> {
    let id = uuid::Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO transactions (id, account_id, date, amount, category, description) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, tx.account_id, tx.date.format("%Y-%m-%d").to_string(), tx.amount, tx.category, tx.description],
    )?;

    // Update account balance
    let current_balance = conn
        .query_row(
            "SELECT balance FROM accounts WHERE id = ?1",
            params![tx.account_id],
            |row| row.get::<_, f64>(0),
        )
        .unwrap_or(0.0);

    update_account_balance(conn, &tx.account_id, current_balance + tx.amount)?;

    Ok(id)
}

pub fn get_transactions_by_period(
    conn: &Connection,
    start: NaiveDate,
    end: NaiveDate,
) -> Result<Vec<Transaction>> {
    let mut stmt = conn.prepare(
        "SELECT t.id, t.account_id, a.name as account_name, t.date, t.amount, t.category, t.description 
         FROM transactions t JOIN accounts a ON t.account_id = a.id 
         WHERE t.date >= ?1 AND t.date <= ?2 ORDER BY t.date DESC"
    )?;

    let rows = stmt.query_map(
        params![
            start.format("%Y-%m-%d").to_string(),
            end.format("%Y-%m-%d").to_string()
        ],
        |row| {
            Ok(Transaction {
                id: row.get(0)?,
                account_id: row.get(1)?,
                account_name: row.get(2)?,
                date: NaiveDate::parse_from_str(&row.get::<_, String>(3)?, "%Y-%m-%d").map_err(
                    |e| {
                        rusqlite::Error::FromSqlConversionFailure(
                            3,
                            rusqlite::types::Type::Text,
                            e.to_string().into(),
                        )
                    },
                )?,
                amount: row.get(4)?,
                category: row.get(5)?,
                description: row.get(6)?,
            })
        },
    )?;

    rows.collect::<Result<Vec<_>, _>>()
        .context("Failed to collect results")
}

pub fn get_spending_by_category(
    conn: &Connection,
    start: NaiveDate,
    end: NaiveDate,
) -> Result<Vec<(String, f64)>> {
    let mut stmt = conn.prepare(
        "SELECT category, SUM(amount) as total FROM transactions 
         WHERE date >= ?1 AND date <= ?2 AND amount < 0 GROUP BY category ORDER BY total ASC",
    )?;

    let rows = stmt.query_map(
        params![
            start.format("%Y-%m-%d").to_string(),
            end.format("%Y-%m-%d").to_string()
        ],
        |row| Ok((row.get::<_, String>(0)?, row.get::<_, f64>(1)?)),
    )?;

    rows.collect::<Result<Vec<_>, _>>()
        .context("Failed to collect results")
}

// Budget operations
pub fn create_budget(conn: &Connection, budget: Budget) -> Result<String> {
    let id = uuid::Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO budgets (id, category, period, amount, start_date, end_date) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, budget.category, budget.period, budget.amount, budget.start_date.format("%Y-%m-%d").to_string(), budget.end_date.map(|d| d.format("%Y-%m-%d").to_string())],
    )?;
    Ok(id)
}

pub fn get_active_budgets(conn: &Connection) -> Result<Vec<Budget>> {
    let today = chrono::Utc::now().date_naive();
    let mut stmt = conn.prepare(
        "SELECT id, category, period, amount, start_date, end_date FROM budgets 
         WHERE (end_date IS NULL OR end_date >= ?1) AND start_date <= ?1",
    )?;

    let rows = stmt.query_map(params![today.format("%Y-%m-%d").to_string()], |row| {
        Ok(Budget {
            id: row.get(0)?,
            category: row.get(1)?,
            period: row.get(2)?,
            amount: row.get(3)?,
            start_date: NaiveDate::parse_from_str(&row.get::<_, String>(4)?, "%Y-%m-%d").map_err(
                |e| {
                    rusqlite::Error::FromSqlConversionFailure(
                        4,
                        rusqlite::types::Type::Text,
                        e.to_string().into(),
                    )
                },
            )?,
            end_date: row
                .get::<_, Option<String>>(5)?
                .and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok()),
        })
    })?;

    rows.collect::<Result<Vec<_>, _>>()
        .context("Failed to collect results")
}

// Investment operations
pub fn add_investment(conn: &Connection, inv: Investment) -> Result<String> {
    let id = uuid::Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO investments (id, account_id, symbol, name, quantity, cost_basis, current_price) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![id, inv.account_id, inv.symbol, inv.name, inv.quantity, inv.cost_basis, inv.current_price],
    )?;
    Ok(id)
}

pub fn get_portfolio(conn: &Connection) -> Result<Vec<Investment>> {
    let mut stmt = conn.prepare(
        "SELECT i.id, i.account_id, a.name as account_name, i.symbol, i.name, i.quantity, i.cost_basis, i.current_price 
         FROM investments i JOIN accounts a ON i.account_id = a.id"
    )?;

    let rows = stmt.query_map([], |row| {
        Ok(Investment {
            id: row.get(0)?,
            account_id: row.get(1)?,
            account_name: row.get(2)?,
            symbol: row.get(3)?,
            name: row.get(4)?,
            quantity: row.get(5)?,
            cost_basis: row.get(6)?,
            current_price: row.get(7)?,
        })
    })?;

    rows.collect::<Result<Vec<_>, _>>()
        .context("Failed to collect results")
}

// Debt operations
pub fn add_debt(conn: &Connection, debt: Debt) -> Result<String> {
    let id = uuid::Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO debts (id, name, balance, interest_rate, minimum_payment, strategy) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, debt.name, debt.balance, debt.interest_rate, debt.minimum_payment, debt.strategy],
    )?;
    Ok(id)
}

pub fn get_all_debts(conn: &Connection) -> Result<Vec<Debt>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, balance, interest_rate, minimum_payment, payoff_date, strategy FROM debts"
    )?;

    let rows = stmt.query_map([], |row| {
        Ok(Debt {
            id: row.get(0)?,
            name: row.get(1)?,
            balance: row.get(2)?,
            interest_rate: row.get(3)?,
            minimum_payment: row.get(4)?,
            payoff_date: row
                .get::<_, Option<String>>(5)?
                .and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok()),
            strategy: row.get(6)?,
        })
    })?;

    rows.collect::<Result<Vec<_>, _>>()
        .context("Failed to collect results")
}

pub fn record_debt_payment(
    conn: &Connection,
    debt_id: &str,
    date: NaiveDate,
    amount: f64,
) -> Result<String> {
    let id = uuid::Uuid::new_v4().to_string();

    // Calculate principal vs interest
    let debt = conn.query_row(
        "SELECT balance, interest_rate FROM debts WHERE id = ?1",
        params![debt_id],
        |row| Ok((row.get::<_, f64>(0)?, row.get::<_, f64>(1)?)),
    )?;

    let monthly_interest = debt.0 * (debt.1 / 12.0);
    let interest_portion = amount.min(monthly_interest);
    let principal_portion = amount - interest_portion;

    conn.execute(
        "INSERT INTO debt_payments (id, debt_id, date, amount, principal, interest) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, debt_id, date.format("%Y-%m-%d").to_string(), amount, principal_portion, interest_portion],
    )?;

    // Update debt balance
    conn.execute(
        "UPDATE debts SET balance = balance - ?1 WHERE id = ?2",
        params![principal_portion, debt_id],
    )?;

    Ok(id)
}

// Insight operations (knowledge persistence)
pub fn add_insight(
    conn: &Connection,
    insight_type: &str,
    content: &str,
    confidence: f64,
) -> Result<String> {
    let id = uuid::Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO insights (id, type, content, confidence) VALUES (?1, ?2, ?3, ?4)",
        params![id, insight_type, content, confidence],
    )?;
    Ok(id)
}

pub fn get_unacknowledged_insights(conn: &Connection) -> Result<Vec<Insight>> {
    let mut stmt = conn.prepare(
        "SELECT id, type, content, confidence, created_at FROM insights WHERE acknowledged = 0 ORDER BY created_at DESC LIMIT 10"
    )?;

    let rows = stmt.query_map([], |row| {
        Ok(Insight {
            id: row.get(0)?,
            type_: row.get(1)?,
            content: row.get(2)?,
            confidence: row.get(3)?,
            created_at: row.get::<_, String>(4)?,
        })
    })?;

    rows.collect::<Result<Vec<_>, _>>()
        .context("Failed to collect results")
}
