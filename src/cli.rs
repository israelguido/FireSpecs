//! Command-line definition. Parsing only; behavior lives in [`crate::run`].

use clap::{Parser, Subcommand};

/// Spec-driven work runner with evidence tracking.
#[derive(Debug, Parser)]
#[command(name = "firespecs", version, about)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

/// Available subcommands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Subcommand)]
pub enum Command {
    /// Create firespecs.toml and spec templates without overwriting existing files.
    Init,
    /// Check the local environment and report each prerequisite.
    Doctor,
}
