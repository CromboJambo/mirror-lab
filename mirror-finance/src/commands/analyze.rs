//! Financial analysis and insight generation.
//!
//! This module analyzes financial data and generates actionable insights,
//! storing them for future reference (the "knowledge learned" aspect).

use anyhow::Result;
use chrono::{Duration, Utc};
use std::path::Path;

use crate::db;

pub fn run(db_path: &Path, focus: String) -> Result<()> {
    let conn = db::open_db(db_path)?;
    db::init_schema(&conn)?;

    println!("Analyzing financial situation...");
    println!();

    // Show any previous insights first
    let past_insights = db::get_unacknowledged_insights(&conn)?;
    if !past_insights.is_empty() {
        println!("Previous insights:");
        for insight in &past_insights {
            println!("  [{}] {}", insight.type_, insight.content);
        }
        println!();
    }

    match focus.as_str() {
        "all" | "" => {
            analyze_spending(&conn)?;
            analyze_budgets(&conn)?;
            analyze_portfolio(&conn)?;
            analyze_debt(&conn)?;
        }
        "spending" => {
            analyze_spending(&conn)?;
        }
        "budget" => {
            analyze_budgets(&conn)?;
        }
        "portfolio" => {
            analyze_portfolio(&conn)?;
        }
        "debt" => {
            analyze_debt(&conn)?;
        }
        _ => {
            println!("Unknown focus: {}", focus);
        }
    }

    Ok(())
}

fn analyze_spending(conn: &rusqlite::Connection) -> Result<()> {
    println!("=== Spending Analysis ===");

    let end = Utc::now().date_naive();
    let start_30d = end - Duration::days(30);
    let start_60d = end - Duration::days(60);

    let spending_30d = db::get_spending_by_category(conn, start_30d, end)?;
    let spending_60d = db::get_spending_by_category(conn, start_60d, start_30d)?;

    if spending_30d.is_empty() {
        println!("No spending data for the last 30 days.");
        return Ok(());
    }

    let total_30d: f64 = spending_30d.iter().map(|(_, amt)| -amt).sum();
    let total_60d: f64 = spending_60d.iter().map(|(_, amt)| -amt).sum();

    println!("Total spending (last 30 days): ${:.2}", total_30d);

    if total_60d > 0.0 {
        let change = ((total_30d - total_60d) / total_60d) * 100.0;
        if change > 5.0 {
            db::add_insight(
                conn,
                "spending",
                &format!(
                    "Spending increased {:.1}% compared to previous month.",
                    change
                ),
                0.8,
            )?;
            println!("⚠ Spending increased {:.1}% vs previous month", change);
        } else if change < -5.0 {
            db::add_insight(
                conn,
                "spending",
                &format!(
                    "Spending decreased {:.1}% compared to previous month.",
                    -change
                ),
                0.8,
            )?;
            println!("✓ Spending decreased {:.1}% vs previous month", -change);
        }
    }

    // Identify largest spending categories
    if let Some((top_cat, top_amt)) = spending_30d.first() {
        let pct = (-top_amt / total_30d) * 100.0;
        if pct > 30.0 {
            db::add_insight(
                conn,
                "spending",
                &format!("{} accounts for {:.1}% of monthly spending.", top_cat, pct),
                0.9,
            )?;
            println!("⚠ {} is {:.1}% of spending", top_cat, pct);
        }
    }

    println!();
    Ok(())
}

fn analyze_budgets(conn: &rusqlite::Connection) -> Result<()> {
    println!("=== Budget Analysis ===");

    let budgets = db::get_active_budgets(conn)?;

    if budgets.is_empty() {
        println!("No active budgets configured.");
        return Ok(());
    }

    for budget in &budgets {
        // Simplified: would calculate actual spending vs budget here
        println!("  {} budget: ${:.2}/month", budget.category, budget.amount);
    }

    println!();
    Ok(())
}

fn analyze_portfolio(conn: &rusqlite::Connection) -> Result<()> {
    println!("=== Portfolio Analysis ===");

    let positions = db::get_portfolio(conn)?;

    if positions.is_empty() {
        println!("No investment positions.");
        return Ok(());
    }

    let total_cost: f64 = positions.iter().map(|p| p.quantity * p.cost_basis).sum();
    let total_value: f64 = positions
        .iter()
        .map(|p| {
            p.current_price
                .map(|price| p.quantity * price)
                .unwrap_or(p.quantity * p.cost_basis)
        })
        .sum();

    let gain = total_value - total_cost;
    let gain_pct = if total_cost > 0.0 {
        (gain / total_cost) * 100.0
    } else {
        0.0
    };

    println!("Total portfolio value: ${:.2}", total_value);
    println!("Total gain/loss: ${:+.2} ({:+.1}%)", gain, gain_pct);

    if gain_pct > 10.0 {
        db::add_insight(
            conn,
            "portfolio",
            &format!(
                "Portfolio up {:.1}% — consider taking some profits.",
                gain_pct
            ),
            0.7,
        )?;
    } else if gain_pct < -10.0 {
        db::add_insight(
            conn,
            "portfolio",
            &format!("Portfolio down {:.1}% — review positions.", -gain_pct),
            0.7,
        )?;
    }

    println!();
    Ok(())
}

fn analyze_debt(conn: &rusqlite::Connection) -> Result<()> {
    println!("=== Debt Analysis ===");

    let debts = db::get_all_debts(conn)?;

    if debts.is_empty() {
        println!("No debts recorded.");
        return Ok(());
    }

    let total_balance: f64 = debts.iter().map(|d| d.balance).sum();
    let total_min_payments: f64 = debts.iter().map(|d| d.minimum_payment).sum();

    println!("Total debt balance: ${:.2}", total_balance);
    println!("Total minimum payments: ${:.2}/month", total_min_payments);

    // Find highest interest rate debt
    if let Some(highest) = debts
        .iter()
        .max_by(|a, b| a.interest_rate.partial_cmp(&b.interest_rate).unwrap())
    {
        db::add_insight(
            conn,
            "debt",
            &format!(
                "Highest interest debt: {} at {:.2}%. Focus payments here (avalanche method).",
                highest.name,
                highest.interest_rate * 100.0
            ),
            0.95,
        )?;
        println!(
            "⚠ Highest rate: {} ({:.2}%)",
            highest.name,
            highest.interest_rate * 100.0
        );
    }

    println!();
    Ok(())
}
