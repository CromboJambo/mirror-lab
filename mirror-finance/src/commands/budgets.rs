//! Budget management commands.

use anyhow::Result;
use chrono::Utc;
use clap::Subcommand;
use std::path::Path;

use crate::db;

#[derive(Subcommand)]
pub enum BudgetCmd {
    /// Create a new budget
    Create {
        #[arg(short, long)]
        category: String,
        #[arg(short, long)]
        amount: f64,
        #[arg(short, long, default_value = "monthly")]
        period: String,
    },
    /// List active budgets and their status
    Status,
}

pub fn run(db_path: &Path, cmd: BudgetCmd) -> Result<()> {
    let conn = db::open_db(db_path)?;
    db::init_schema(&conn)?;

    match cmd {
        BudgetCmd::Create {
            category,
            amount,
            period,
        } => {
            let budget = crate::models::Budget {
                id: String::new(),
                category,
                period,
                amount,
                start_date: Utc::now().date_naive(),
                end_date: None,
            };

            let id = db::create_budget(&conn, budget)?;
            println!("✓ Budget created (id: {})", &id[..8]);
        }
        BudgetCmd::Status => {
            let budgets = db::get_active_budgets(&conn)?;

            if budgets.is_empty() {
                println!("No active budgets. Create one with 'budget create'.");
                return Ok(());
            }

            println!("Active budgets:");
            for budget in budgets {
                println!(
                    "  {} ({}/{}): ${:.2} / ${:.2}",
                    budget.category,
                    budget.period,
                    budget.start_date.format("%Y-%m"),
                    // Simplified: show budget amount vs 0 spent for now
                    0.0,
                    budget.amount
                );
            }
        }
    }

    Ok(())
}
