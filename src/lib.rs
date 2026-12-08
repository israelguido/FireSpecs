//! FireSpecs library: CLI definition, configuration, error types and command
//! dispatch.

pub mod cli;
pub mod config;
pub mod doctor;
pub mod error;
pub mod fsutil;
pub mod init;
pub mod metrics;
pub mod plan;
pub mod plan_metrics;
pub mod pricing;
pub mod queue;
pub mod usage;

use std::path::Path;

pub use cli::{Cli, Command, MetricsCommand, PlanCommand, TicketCommand};
pub use config::Config;
pub use error::{Error, ExitCode, Result};

/// Run a parsed command against the repository rooted at `root`.
pub fn run(command: Command, root: &Path) -> Result<()> {
    match command {
        Command::Init => {
            let report = init::init(root)?;
            for path in &report.created {
                println!("created  {}", path.display());
            }
            for path in &report.skipped {
                println!("kept     {} (already exists)", path.display());
            }
            Ok(())
        }
        Command::Doctor => doctor::run(root, doctor::current_path().as_deref()),
        Command::Metrics(cmd) => metrics::run(cmd, root, &metrics::Env::from_process()),
        Command::Plan(PlanCommand::Approve { file }) => plan::run_approve(root, &file),
        Command::Plan(PlanCommand::Delete { file, force }) => plan::run_delete(root, &file, force),
        Command::Ticket(cmd) => match cmd {
            TicketCommand::Approve { file, ticket } => {
                queue::run(root, &file, &ticket, queue::Action::Approve)
            }
            TicketCommand::Move { file, ticket, to } => {
                queue::run(root, &file, &ticket, queue::Action::Move(to))
            }
            TicketCommand::Unapprove { file, ticket } => {
                queue::run(root, &file, &ticket, queue::Action::Unapprove)
            }
        },
    }
}
