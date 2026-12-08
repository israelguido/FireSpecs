//! `firespecs doctor`: check the local environment without running the
//! project's test suite and without printing secrets.

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::config::{Config, EngineKind, CONFIG_FILE};
use crate::error::{Error, Result};

/// Outcome of a single check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok,
    /// Not fatal; shown for information.
    Warn,
    /// A required prerequisite is missing.
    Fail,
    /// Not evaluated because an earlier check failed.
    Skipped,
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(match self {
            Status::Ok => "ok",
            Status::Warn => "warn",
            Status::Fail => "FAIL",
            Status::Skipped => "skip",
        })
    }
}

/// Result of one named check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub name: &'static str,
    pub status: Status,
    pub detail: String,
    /// How to fix a failing check.
    pub fix: Option<String>,
}

impl Check {
    fn ok(name: &'static str, detail: impl Into<String>) -> Self {
        Self::new(name, Status::Ok, detail, None)
    }

    fn fail(name: &'static str, detail: impl Into<String>, fix: impl Into<String>) -> Self {
        Self::new(name, Status::Fail, detail, Some(fix.into()))
    }

    fn skipped(name: &'static str, reason: &str) -> Self {
        Self::new(name, Status::Skipped, reason, None)
    }

    fn new(
        name: &'static str,
        status: Status,
        detail: impl Into<String>,
        fix: Option<String>,
    ) -> Self {
        Self {
            name,
            status,
            detail: detail.into(),
            fix,
        }
    }
}

impl fmt::Display for Check {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{:<4}] {}: {}", self.status, self.name, self.detail)?;
        if let Some(fix) = &self.fix {
            write!(f, "\n       fix: {fix}")?;
        }
        Ok(())
    }
}

/// All checks, in display order.
#[derive(Debug)]
pub struct Report {
    pub checks: Vec<Check>,
    /// Set when `firespecs.toml` exists but is invalid.
    pub config_error: Option<String>,
}

impl Report {
    /// Exit status under the CLI contract: invalid configuration is 2, a
    /// missing prerequisite is 3.
    pub fn outcome(&self) -> Result<()> {
        if let Some(err) = &self.config_error {
            return Err(Error::Usage(err.clone()));
        }
        let failed: Vec<&str> = self
            .checks
            .iter()
            .filter(|c| c.status == Status::Fail)
            .map(|c| c.name)
            .collect();
        if failed.is_empty() {
            Ok(())
        } else {
            Err(Error::Blocked(format!(
                "missing prerequisite(s): {}",
                failed.join(", ")
            )))
        }
    }
}

/// Run every check for the repository at `root`. Executables are looked up in
/// `path_var` (the `PATH` value).
pub fn diagnose(root: &Path, path_var: Option<&OsStr>) -> Report {
    let mut checks = Vec::new();
    let mut config_error = None;

    let config = match check_workdir(root) {
        (check, Ok(config)) => {
            checks.push(check);
            Some(config)
        }
        (check, Err(invalid)) => {
            config_error = invalid;
            checks.push(check);
            None
        }
    };

    let git = find_executable("git", root, path_var);
    checks.push(check_git(git.as_deref()));
    checks.push(match &git {
        Some(git) => check_worktree(git, root),
        None => Check::skipped("worktree", "git is not available"),
    });

    match &config {
        Some(config) => {
            checks.push(check_engine(config));
            checks.push(check_credentials(config));
            checks.push(check_test_command(config, root, path_var));
        }
        None => {
            for name in ["engine", "credentials", "test command"] {
                checks.push(Check::skipped(name, "configuration not loaded"));
            }
        }
    }

    Report {
        checks,
        config_error,
    }
}

/// Print the report and return the contract outcome.
pub fn run(root: &Path, path_var: Option<&OsStr>) -> Result<()> {
    let report = diagnose(root, path_var);
    for check in &report.checks {
        println!("{check}");
    }
    report.outcome()
}

/// Working directory and configuration. On error, the inner option carries the
/// message when the configuration exists but is invalid.
fn check_workdir(root: &Path) -> (Check, std::result::Result<Config, Option<String>>) {
    const NAME: &str = "working directory";
    if !root.is_dir() {
        return (
            Check::fail(
                NAME,
                format!("{} is not a directory", root.display()),
                "run firespecs from the repository root",
            ),
            Err(None),
        );
    }
    let path = root.join(CONFIG_FILE);
    if !path.exists() {
        return (
            Check::fail(
                NAME,
                format!("{CONFIG_FILE} not found in {}", root.display()),
                "run `firespecs init` in the repository root",
            ),
            Err(None),
        );
    }
    match Config::load(&path) {
        Ok(config) => (
            Check::ok(NAME, format!("{} ({CONFIG_FILE} loaded)", root.display())),
            Ok(config),
        ),
        Err(err) => {
            let msg = match err {
                Error::Usage(msg) => msg,
                other => other.to_string(),
            };
            (
                Check::fail(NAME, msg.clone(), format!("fix {CONFIG_FILE}")),
                Err(Some(msg)),
            )
        }
    }
}

fn check_git(git: Option<&Path>) -> Check {
    const NAME: &str = "git";
    let Some(git) = git else {
        return Check::fail(
            NAME,
            "`git` not found on PATH",
            "install Git and make sure `git` is on PATH",
        );
    };
    match capture(git, None, &["--version"]) {
        Some(version) => Check::ok(NAME, format!("{version} ({})", git.display())),
        None => Check::fail(
            NAME,
            format!("`{} --version` failed", git.display()),
            "reinstall Git",
        ),
    }
}

fn check_worktree(git: &Path, root: &Path) -> Check {
    const NAME: &str = "worktree";
    if capture(git, Some(root), &["rev-parse", "--is-inside-work-tree"]).as_deref() != Some("true")
    {
        return Check::fail(
            NAME,
            format!("{} is not inside a Git work tree", root.display()),
            "run `git init`, or run firespecs inside a repository",
        );
    }
    let Some(status) = capture(git, Some(root), &["status", "--porcelain"]) else {
        return Check::fail(NAME, "`git status` failed", "check the repository state");
    };
    let changes = status.lines().filter(|l| !l.is_empty()).count();
    let linked = linked_worktree(git, root);

    match (changes, linked) {
        (0, false) => Check::ok(NAME, "clean (main checkout)"),
        (0, true) => Check::ok(NAME, "clean (linked worktree)"),
        (n, true) => Check::ok(
            NAME,
            format!("{n} uncommitted change(s), isolated in a linked worktree"),
        ),
        (n, false) => Check::fail(
            NAME,
            format!("{n} uncommitted change(s) in the main checkout"),
            "commit or stash the changes, or work in a linked worktree (`git worktree add`)",
        ),
    }
}

/// True when `root` belongs to a worktree created with `git worktree add`.
fn linked_worktree(git: &Path, root: &Path) -> bool {
    let out = capture(
        git,
        Some(root),
        &[
            "rev-parse",
            "--path-format=absolute",
            "--git-dir",
            "--git-common-dir",
        ],
    );
    let Some(out) = out else { return false };
    let mut lines = out.lines();
    match (lines.next(), lines.next()) {
        (Some(git_dir), Some(common)) => canonical(git_dir) != canonical(common),
        _ => false,
    }
}

fn check_engine(config: &Config) -> Check {
    match config.engine.kind {
        EngineKind::Mock => Check::ok(
            "engine",
            format!("mock (built-in, firespecs {})", env!("CARGO_PKG_VERSION")),
        ),
    }
}

fn check_credentials(config: &Config) -> Check {
    match config.engine.kind {
        EngineKind::Mock => Check::ok("credentials", "not required for the mock engine"),
    }
}

/// Look the test command up without running it.
fn check_test_command(config: &Config, root: &Path, path_var: Option<&OsStr>) -> Check {
    const NAME: &str = "test command";
    let tests = &config.tests;
    let Some(program) = tests.command.split_whitespace().next() else {
        return if tests.required {
            Check::fail(
                NAME,
                "tests.command is empty but tests are required",
                format!("set tests.command in {CONFIG_FILE}"),
            )
        } else {
            Check::new(NAME, Status::Warn, "tests.command is empty", None)
        };
    };
    match find_executable(program, root, path_var) {
        Some(path) => Check::ok(
            NAME,
            format!("`{program}` found at {} (not run)", path.display()),
        ),
        None if tests.required => Check::fail(
            NAME,
            format!("`{program}` not found"),
            format!("install `{program}` or change tests.command in {CONFIG_FILE}"),
        ),
        None => Check::new(
            NAME,
            Status::Warn,
            format!("`{program}` not found; tests are not required"),
            None,
        ),
    }
}

/// Resolve `program` the way a shell would: a name containing a path
/// separator is taken relative to `root`, anything else is searched in PATH.
pub fn find_executable(program: &str, root: &Path, path_var: Option<&OsStr>) -> Option<PathBuf> {
    if program.contains(std::path::MAIN_SEPARATOR) || program.contains('/') {
        let path = root.join(program);
        return is_executable(&path).then_some(path);
    }
    let path_var = path_var?;
    std::env::split_paths(path_var)
        .map(|dir| dir.join(program))
        .find(|candidate| is_executable(candidate))
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

/// Run `program args` and return trimmed stdout on success. Output is captured,
/// never echoed.
fn capture(program: &Path, cwd: Option<&Path>, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new(program);
    cmd.args(args);
    if let Some(cwd) = cwd {
        cmd.current_dir(cwd);
    }
    let out = cmd.output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

fn canonical(path: &str) -> PathBuf {
    let path = PathBuf::from(path);
    path.canonicalize().unwrap_or(path)
}

/// PATH of the current process.
pub fn current_path() -> Option<OsString> {
    std::env::var_os("PATH")
}
