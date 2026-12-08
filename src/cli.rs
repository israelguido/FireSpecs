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
    /// Queue a plan's tickets for execution (its `## Fila` section).
    #[command(subcommand)]
    Ticket(TicketCommand),
}

/// `firespecs ticket` subcommands. None of them commits.
#[derive(Debug, Clone, PartialEq, Eq, Subcommand)]
pub enum TicketCommand {
    /// Approve a TO-DO or BLOCKED ticket of an APPROVED plan: it joins the end
    /// of the queue (or goes just before the first queued ticket it blocks).
    Approve {
        /// Plan file, e.g. docs/plans/my-feature.plan.md.
        file: PathBuf,
        /// Ticket id, e.g. T3.
        ticket: String,
    },
    /// Move a queued ticket to another position (from 1).
    Move {
        /// Plan file, e.g. docs/plans/my-feature.plan.md.
        file: PathBuf,
        /// Ticket id, e.g. T3.
        ticket: String,
        /// New position in the queue, from 1.
        #[arg(long)]
        to: usize,
    },
    /// Take a ticket out of the queue.
    Unapprove {
        /// Plan file, e.g. docs/plans/my-feature.plan.md.
        file: PathBuf,
        /// Ticket id, e.g. T3.
        ticket: String,
    },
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
    /// Delete a plan file from the working tree. Refuses when git could not
    /// restore it or a ticket is IN PROGRESS, unless --force. Does not commit.
    Delete {
        /// Plan file, e.g. docs/plans/my-feature.plan.md.
        file: PathBuf,
        /// Delete even when git could not restore the file or a ticket is
        /// IN PROGRESS. Only for a person at a terminal.
        #[arg(long)]
        force: bool,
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
