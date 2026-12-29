//! mirror-finance — Financial planning CLI that learns from your history.
//!
//! Status: stub — segmentation and masking of known financial data. Budget,
//! debt, and portfolio commands are unwired scaffolding (marked in-place).
//! Read-only access to financial data, suggests but doesn't execute.
//! No mirror-log integration yet — knowledge persistence is planned, not wired.

mod bank_statement;
mod db;
mod email;
mod models;
mod commands {
    pub mod analyze;
    pub mod budgets;
    pub mod debt;
    pub mod portfolio;
    pub mod transactions;
}

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::{Path, PathBuf};

#[derive(Parser)]
#[command(
    name = "mirror-finance",
    version,
    about = "Financial planner that learns from your history"
)]
struct Cli {
    #[arg(short, long, default_value = None, help = "Database path (default: ~/.config/mirror-finance/finance.db)")]
    db_path: Option<PathBuf>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Manage transactions
    Transaction {
        #[command(subcommand)]
        cmd: commands::transactions::TransactionCmd,
    },
    /// Manage budgets
    Budget {
        #[command(subcommand)]
        cmd: commands::budgets::BudgetCmd,
    },
    /// Manage investment portfolio
    Portfolio {
        #[command(subcommand)]
        cmd: commands::portfolio::PortfolioCmd,
    },
    /// Manage debt payoff plans
    Debt {
        #[command(subcommand)]
        cmd: commands::debt::DebtCmd,
    },
    /// Analyze financial situation and get suggestions
    Analyze {
        #[arg(
            short,
            long,
            default_value = "all",
            help = "Analysis type: all, budget, spending, portfolio, debt"
        )]
        focus: String,
    },
    /// Search email for bills and payment info
    Email {
        #[command(subcommand)]
        cmd: EmailCmd,
    },
    /// Analyze bank statement CSV for recurring bills
    ImportStatement {
        #[arg(help = "Path to bank statement CSV file")]
        path: PathBuf,
    },
}

#[derive(Subcommand)]
enum EmailCmd {
    /// Find recent bills in Gmail
    FindBills,
}

fn default_db_path() -> PathBuf {
    let base_dirs = directories::BaseDirs::new().unwrap();
    let config_dir = base_dirs.config_dir();
    let finance_dir = config_dir.join("mirror-finance");
    std::fs::create_dir_all(&finance_dir).ok();
    finance_dir.join("finance.db")
}

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let cli = Cli::parse();
    let db_path = cli.db_path.unwrap_or_else(default_db_path);

    tracing::debug!("Using database: {}", db_path.display());

    match cli.command {
        Commands::Transaction { cmd } => commands::transactions::run(&db_path, cmd),
        Commands::Budget { cmd } => commands::budgets::run(&db_path, cmd),
        Commands::Portfolio { cmd } => commands::portfolio::run(&db_path, cmd),
        Commands::Debt { cmd } => commands::debt::run(&db_path, cmd),
        Commands::Analyze { focus } => commands::analyze::run(&db_path, focus),
        Commands::Email { cmd } => match cmd {
            EmailCmd::FindBills => find_bills_command(&db_path),
        },
        Commands::ImportStatement { path } => import_statement_command(&path),
    }
}

fn find_bills_command(db_path: &Path) -> Result<()> {
    println!("Searching Gmail for bills...");

    let config = email::GmailConfig::load()?;
    println!("Connected to Gmail as {}", config.email);

    let bills = email::find_bills(&config)?;

    if bills.is_empty() {
        println!("No bill-related emails found.");
    } else {
        println!("Found {} bill-related emails:", bills.len());
        for (i, bill) in bills.iter().enumerate() {
            println!("\n--- Bill {} ---", i + 1);
            println!("{}", bill);
        }

        // Store findings as insights
        let conn = db::open_db(db_path)?;
        db::add_insight(
            &conn,
            "email_search",
            format!("Found {} bill emails via IMAP search", bills.len()).as_str(),
            0.9,
        )?;
    }

    Ok(())
}

fn import_statement_command(path: &Path) -> Result<()> {
    println!("Importing bank statement from: {}", path.display());

    let transactions = bank_statement::parse_csv(&path.to_string_lossy())?;
    println!("Parsed {} transactions", transactions.len());

    // Identify recurring bills
    let bills = bank_statement::identify_bills(&transactions);
    println!("\nIdentified {} recurring bill patterns:", bills.len());

    for (i, bill) in bills.iter().enumerate() {
        println!(
            "\n{}. {} - ${:.2} (every ~{} days)",
            i + 1,
            bill.payee,
            bill.average_amount,
            bill.frequency_days
        );
        println!("   Last payment: {}", bill.last_payment_date);
        if let Some(next) = &bill.next_expected_date {
            println!("   Next expected: {}", next);
        }
        println!("   Payment count: {}", bill.payment_count);
    }

    Ok(())
}
