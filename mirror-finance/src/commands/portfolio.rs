//! Investment portfolio commands.

use anyhow::Result;
use clap::Subcommand;
use std::path::Path;

use crate::db;

#[derive(Subcommand)]
pub enum PortfolioCmd {
    /// Add an investment position
    Add {
        #[arg(short, long)]
        account: String,
        #[arg(short, long)]
        symbol: String,
        #[arg(short, long)]
        quantity: f64,
        #[arg(short = 'C', long)]
        cost_basis: f64,
        #[arg(short, long)]
        current_price: Option<f64>,
    },
    /// View portfolio summary
    Summary,
}

pub fn run(db_path: &Path, cmd: PortfolioCmd) -> Result<()> {
    let conn = db::open_db(db_path)?;
    db::init_schema(&conn)?;

    match cmd {
        PortfolioCmd::Add {
            account,
            symbol,
            quantity,
            cost_basis,
            current_price,
        } => {
            let account_id = db::get_or_create_account(&conn, &account, "investment")?;

            let inv = crate::models::Investment {
                id: String::new(),
                account_id,
                account_name: Some(account.clone()),
                symbol,
                name: None,
                quantity,
                cost_basis,
                current_price,
            };

            let id = db::add_investment(&conn, inv)?;
            println!("✓ Investment added (id: {})", &id[..8]);
        }
        PortfolioCmd::Summary => {
            let positions = db::get_portfolio(&conn)?;

            if positions.is_empty() {
                println!("No investment positions. Add one with 'portfolio add'.");
                return Ok(());
            }

            println!("Portfolio summary:");
            println!(
                "{:<10} {:>10} {:>12} {:>12} {:>10}",
                "Symbol", "Shares", "Cost Basis", "Current Value", "Gain/Loss"
            );

            let mut total_cost = 0.0;
            let mut total_value = 0.0;

            for inv in positions {
                let cost = inv.quantity * inv.cost_basis;
                let value = inv.current_price.map(|p| inv.quantity * p).unwrap_or(cost);
                let gain_loss = value - cost;

                total_cost += cost;
                total_value += value;

                println!(
                    "{:<10} {:>10.2} {:>12.2} {:>12.2} {:>+10.2}",
                    inv.symbol, inv.quantity, cost, value, gain_loss
                );
            }

            println!("{:-<54}", "");
            let total_gain = total_value - total_cost;
            println!(
                "{:<10} {:>10} {:>12.2} {:>12.2} {:>+10.2}",
                "TOTAL", "", total_cost, total_value, total_gain
            );
        }
    }

    Ok(())
}
