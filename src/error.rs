//! Error types and the process exit-code contract.

use std::fmt;

/// Exit codes defined by the FireSpecs CLI contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ExitCode {
    /// The command completed successfully.
    Success = 0,
    /// The command ran but failed.
    Failure = 1,
    /// Invalid configuration or command-line usage.
    Usage = 2,
    /// A required prerequisite is missing; the command cannot proceed.
    Blocked = 3,
    /// Reserved for user interruption (SIGINT); not produced yet.
    Interrupted = 130,
}

impl ExitCode {
    /// Numeric value returned to the operating system.
    pub fn code(self) -> u8 {
        self as u8
    }
}

impl From<ExitCode> for std::process::ExitCode {
    fn from(code: ExitCode) -> Self {
        std::process::ExitCode::from(code.code())
    }
}

/// Errors produced by FireSpecs commands.
#[derive(Debug)]
pub enum Error {
    /// The command ran and failed.
    Failure(String),
    /// Invalid configuration or usage.
    Usage(String),
    /// A prerequisite is missing; the message says what to fix.
    Blocked(String),
    /// The command exists but is not implemented yet.
    NotImplemented(&'static str),
    /// An I/O error.
    Io(std::io::Error),
}

impl Error {
    /// Exit code this error maps to under the CLI contract.
    pub fn exit_code(&self) -> ExitCode {
        match self {
            Error::Failure(_) | Error::NotImplemented(_) | Error::Io(_) => ExitCode::Failure,
            Error::Usage(_) => ExitCode::Usage,
            Error::Blocked(_) => ExitCode::Blocked,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Failure(msg) => write!(f, "{msg}"),
            Error::Usage(msg) => write!(f, "invalid usage or configuration: {msg}"),
            Error::Blocked(msg) => write!(f, "blocked: {msg}"),
            Error::NotImplemented(cmd) => write!(f, "`{cmd}` is not implemented yet"),
            Error::Io(err) => write!(f, "I/O error: {err}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(err: std::io::Error) -> Self {
        Error::Io(err)
    }
}

/// Result alias used across the crate.
pub type Result<T> = std::result::Result<T, Error>;
