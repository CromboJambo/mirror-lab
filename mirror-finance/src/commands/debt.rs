//! Debt management commands.

use anyhow::Result;
use chrono::Utc;
use clap::Subcommand;
use std::path::Path;

use crate::db;

#[derive(Subcommand)]
pub enum DebtCmd {
    /// Add a new debt
    Add {
        #[arg(short, long)]
        name: String,
        #[arg(short = 'B', long)]
        balance: f64,
        #[arg(short = 'R', long)]
        rate: f64, // annual interest rate as percentage (5.99)
        #[arg(short = 'M', long)]
        minimum: f64,
        #[arg(short, long, default_value = "avalanche")]
        strategy: String,
    },
    /// List all debts and payoff schedule
    Schedule,
    /// Record a payment toward a debt
    Pay {
        #[arg(short, long)]
        name: String,
        #[arg(short, long)]
        amount: f64,
    },
}

pub fn run(db_path: &Path, cmd: DebtCmd) -> Result<()> {
    let conn = db::open_db(db_path)?;
    db::init_schema(&conn)?;

    match cmd {
        DebtCmd::Add {
            name,
            balance,
            rate,
            minimum,
            strategy,
        } => {
            let debt = crate::models::Debt {
                id: String::new(),
                name,
                balance,
                interest_rate: rate / 100.0, // convert percentage to decimal
                minimum_payment: minimum,
                payoff_date: None,
                strategy,
            };

            let id = db::add_debt(&conn, debt)?;
            println!("✓ Debt added (id: {})", &id[..8]);
        }
        DebtCmd::Schedule => {
            let debts = db::get_all_debts(&conn)?;

            if debts.is_empty() {
                println!("No debts recorded. Add one with 'debt add'.");
                return Ok(());
            }

            println!("Debt schedule:");
            println!(
                "{:<20} {:>12} {:>8} {:>10} {:>15}",
                "Name", "Balance", "Rate", "Min Payment", "Est. Payoff"
            );

            for debt in &debts {
                let months =
                    estimate_payoff_months(debt.balance, debt.minimum_payment, debt.interest_rate);
                println!(
                    "{:<20} {:>12.2} {:>7.2}% {:>10.2} {:>13}",
                    debt.name,
                    debt.balance,
                    debt.interest_rate * 100.0,
                    debt.minimum_payment,
                    if months > 0 {
                        format!("{} months", months)
                    } else {
                        "∞".to_string()
                    }
                );
            }

            let total_balance: f64 = debts.iter().map(|d| d.balance).sum();
            println!("{:-<65}", "");
            println!("Total debt: ${:.2}", total_balance);
        }
        DebtCmd::Pay { name, amount } => {
            // Find the debt by name
            let debt = db::get_all_debts(&conn)?
                .into_iter()
                .find(|d| d.name == name);

            match debt {
                Some(debt) => {
                    let payment_date = Utc::now().date_naive();
                    let id = db::record_debt_payment(&conn, &debt.id, payment_date, amount)?;
                    println!("✓ Payment recorded (id: {})", &id[..8]);

                    // Show updated balance
                    let remaining =
                        debt.balance - amount + (debt.balance * debt.interest_rate / 12.0);
                    println!("Remaining balance: ~${:.2}", remaining);
                }
                None => {
                    println!("Debt '{}' not found.", name);
                }
            }
        }
    }

    Ok(())
}

fn estimate_payoff_months(balance: f64, monthly_payment: f64, annual_rate: f64) -> i32 {
    if balance <= 0.0 {
        return 0;
    }

    let monthly_rate = annual_rate / 12.0;

    if monthly_payment <= balance * monthly_rate {
        return -1; // payment only covers interest
    }

    // N = -ln(1 - r*B/P) / ln(1 + r)
    let n = -(1.0 - (monthly_rate * balance) / monthly_payment).ln() / (1.0 + monthly_rate).ln();
    n.ceil() as i32
}
