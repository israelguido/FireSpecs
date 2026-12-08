//! FireSpecs library: CLI definition, error types and command dispatch.

pub mod cli;
pub mod error;

pub use cli::{Cli, Command};
pub use error::{Error, ExitCode, Result};

/// Run a parsed command.
pub fn run(command: Command) -> Result<()> {
    match command {
        Command::Init => Err(Error::NotImplemented("init")),
        Command::Doctor => Err(Error::NotImplemented("doctor")),
    }
}
