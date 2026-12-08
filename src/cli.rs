//! Command-line definition. Parsing only; behavior lives in [`crate::run`].

use std::path::PathBuf;

use clap::{Parser, Subcommand};

/// Spec-driven work runner with evidence tracking.
#[derive(Debug, Parser)]
#[command(name = "firespecs", version, about)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

/// Available subcommands.
#[derive(Debug, Clone, PartialEq, Eq, Subcommand)]
pub enum Command {
    /// Create firespecs.toml and spec templates without overwriting existing files.
    Init,
    /// Check the local environment and report each prerequisite.
    Doctor,
    /// Record time, tokens, estimated cost and commit per ticket in the plan.
    #[command(subcommand)]
    Metrics(MetricsCommand),
    /// Act on a plan in docs/plans/.
    #[command(subcommand)]
    Plan(PlanCommand),
}

/// `firespecs plan` subcommands.
#[derive(Debug, Clone, PartialEq, Eq, Subcommand)]
pub enum PlanCommand {
    /// Approve a plan: its `Status: AWAITING APPROVAL` line becomes
    /// `Status: APPROVED <today> (nenhum ticket iniciado)`. Does not commit.
    Approve {
        /// Plan file, e.g. docs/plans/my-feature.plan.md.
        file: PathBuf,
    },
}

/// `firespecs metrics` subcommands.
///
/// Without `--plan`, the plan is the APPROVED one in docs/plans/ that has a
/// ticket IN PROGRESS.
#[derive(Debug, Clone, PartialEq, Eq, Subcommand)]
pub enum MetricsCommand {
    /// Start timing a ticket (state kept in .firespecs/metrics.json).
    Start {
        /// Ticket id, e.g. T4.
        ticket: String,
        /// Plan file; defaults to the plan with a ticket IN PROGRESS.
        #[arg(long)]
        plan: Option<PathBuf>,
    },
    /// Stop timing a ticket and write its row in the plan's ## Métricas.
    Stop {
        /// Ticket id, e.g. T4.
        ticket: String,
        /// Plan file; defaults to the plan with a ticket IN PROGRESS.
        #[arg(long)]
        plan: Option<PathBuf>,
        /// Commit that delivered the ticket; defaults to HEAD.
        #[arg(long)]
        commit: Option<String>,
    },
    /// Write metrics for a given time window, for tickets already done.
    Record {
        /// Ticket id, e.g. T4.
        ticket: String,
        /// Window start, RFC 3339 (2026-12-08T18:03:09Z).
        #[arg(long)]
        from: String,
        /// Window end, RFC 3339.
        #[arg(long)]
        to: String,
        /// Plan file; defaults to the plan with a ticket IN PROGRESS.
        #[arg(long)]
        plan: Option<PathBuf>,
        /// Commit that delivered the ticket; defaults to HEAD.
        #[arg(long)]
        commit: Option<String>,
    },
    /// Print the plan's metrics with the plan total.
    Show {
        /// Plan file; defaults to the plan with a ticket IN PROGRESS.
        #[arg(long)]
        plan: Option<PathBuf>,
    },
}
