//! Transaction management commands.

use anyhow::Result;
use chrono::{NaiveDate, Utc};
use clap::Subcommand;
use std::path::Path;

use crate::db;

#[derive(Subcommand)]
pub enum TransactionCmd {
    /// Add a new transaction
    Add {
        #[arg(short, long)]
        account: String,
        #[arg(short = 'm', long)]
        amount: f64,
        #[arg(short, long)]
        category: String,
        #[arg(short, long)]
        description: Option<String>,
        #[arg(short = 'D', long)]
        date: Option<String>, // YYYY-MM-DD format
    },
    /// List recent transactions
    List {
        #[arg(short, long, default_value = "30")]
        days: i32,
        #[arg(short, long)]
        category: Option<String>,
    },
    /// Show spending breakdown by category
    Breakdown {
        #[arg(short, long, default_value = "30")]
        days: i32,
    },
}

pub fn run(db_path: &Path, cmd: TransactionCmd) -> Result<()> {
    let conn = db::open_db(db_path)?;
    db::init_schema(&conn)?;

    match cmd {
        TransactionCmd::Add {
            account,
            amount,
            category,
            description,
            date,
        } => {
            let tx_date = if let Some(d) = date {
                NaiveDate::parse_from_str(&d, "%Y-%m-%d")?
            } else {
                Utc::now().date_naive()
            };

            let account_id = db::get_or_create_account(&conn, &account, "checking")?;

            let tx = crate::models::Transaction {
                id: String::new(),
                account_id,
                account_name: Some(account.clone()),
                date: tx_date,
                amount,
                category,
                description,
            };

            let id = db::insert_transaction(&conn, tx)?;
            println!("✓ Transaction added (id: {})", &id[..8]);
        }
        TransactionCmd::List { days, category } => {
            let end = Utc::now().date_naive();
            let start = end - chrono::Duration::days(days as i64);

            let txs = db::get_transactions_by_period(&conn, start, end)?;

            if let Some(cat) = category {
                for tx in txs.into_iter().filter(|t| t.category == cat) {
                    println!(
                        "{:>10}  {:>8.2}  {}  {}",
                        tx.date.format("%Y-%m-%d"),
                        tx.amount,
                        tx.category,
                        tx.description.as_deref().unwrap_or("")
                    );
                }
            } else {
                for tx in txs {
                    println!(
                        "{:>10}  {:>8.2}  {}  {}",
                        tx.date.format("%Y-%m-%d"),
                        tx.amount,
                        tx.category,
                        tx.description.as_deref().unwrap_or("")
                    );
                }
            }
        }
        TransactionCmd::Breakdown { days } => {
            let end = Utc::now().date_naive();
            let start = end - chrono::Duration::days(days as i64);

            let spending = db::get_spending_by_category(&conn, start, end)?;

            println!("Spending breakdown (last {} days):", days);
            for (category, total) in spending {
                println!("  {:>20}: ${:>.2}", category, -total); // negative because expenses are stored as negatives
            }
        }
    }

    Ok(())
}
