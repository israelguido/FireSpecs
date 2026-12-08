//! `firespecs metrics`: time, tokens, estimated cost and commit per ticket,
//! written to the plan's `## Métricas` section.
//!
//! `start` keeps the open windows in `.firespecs/metrics.json` (ignored by
//! Git through `.firespecs/.gitignore`). `stop` and `record` collect tokens
//! from Claude Code's session logs ([`crate::usage`]), price them
//! ([`crate::pricing`]) and write the row ([`crate::plan_metrics`]).

use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::cli::MetricsCommand;
use crate::config::{Config, CONFIG_FILE};
use crate::error::{Error, Result};
use crate::plan_metrics::{self, Commit, Cost, Elapsed, MetricsRow, Tokens};
use crate::pricing;
use crate::usage::{self, Window};

/// Directory for FireSpecs' local state, at the repository root.
pub const STATE_DIR: &str = ".firespecs";

/// File with the open `start` windows, inside [`STATE_DIR`].
pub const STATE_FILE: &str = "metrics.json";

/// Directory that holds the plans, relative to the repository root.
pub const PLANS_DIR: &str = "docs/plans";

/// What the commands read from the process environment, injectable in tests.
#[derive(Debug, Clone)]
pub struct Env {
    /// Current time, milliseconds since the Unix epoch.
    pub now_ms: i64,
    /// `CLAUDE_CONFIG_DIR`.
    pub claude_config_dir: Option<OsString>,
    /// Home directory.
    pub home: Option<PathBuf>,
}

impl Env {
    /// The real clock and environment.
    pub fn from_process() -> Self {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        Self {
            now_ms,
            claude_config_dir: std::env::var_os("CLAUDE_CONFIG_DIR"),
            home: std::env::var_os("HOME").map(PathBuf::from),
        }
    }
}

/// Run a `metrics` subcommand in the repository at `root`.
pub fn run(cmd: MetricsCommand, root: &Path, env: &Env) -> Result<()> {
    match cmd {
        MetricsCommand::Start { ticket, plan } => start(root, env, &ticket, plan.as_deref()),
        MetricsCommand::Stop {
            ticket,
            plan,
            commit,
        } => stop(root, env, &ticket, plan.as_deref(), commit.as_deref()),
        MetricsCommand::Record {
            ticket,
            from,
            to,
            plan,
            commit,
        } => {
            let window = Window::parse(&from, &to)?;
            let plan = select_plan(root, plan.as_deref())?;
            check_ticket(root, &plan, &ticket)?;
            measure_and_write(root, env, &plan, &ticket, window, commit.as_deref())
        }
        MetricsCommand::Show { plan } => show(root, plan.as_deref()),
    }
}

// ---- plan selection ----------------------------------------------------------

/// The plan to use: `explicit` (relative to `root`) when given, else the one
/// APPROVED plan in `docs/plans/` with a ticket IN PROGRESS.
pub fn select_plan(root: &Path, explicit: Option<&Path>) -> Result<PathBuf> {
    if let Some(path) = explicit {
        let path = root.join(path);
        if !path.is_file() {
            return Err(Error::Usage(format!("plan not found: {}", path.display())));
        }
        return Ok(path);
    }
    let dir = root.join(PLANS_DIR);
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .map_err(|e| Error::Usage(format!("{}: cannot list plans: {e}", dir.display())))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.to_string_lossy().ends_with(".plan.md"))
        .collect();
    files.sort();

    let mut approved = Vec::new();
    let mut candidates = Vec::new();
    for path in files {
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        if !plan_metrics::plan_status(&text).is_some_and(|s| s.starts_with("APPROVED")) {
            continue;
        }
        let rel = relative(root, &path);
        approved.push(rel.clone());
        let origin = path.display().to_string();
        let running: Vec<String> = plan_metrics::tickets(&text, &origin)
            .unwrap_or_default()
            .into_iter()
            .filter(|t| t.in_progress())
            .map(|t| t.id)
            .collect();
        if !running.is_empty() {
            candidates.push((path, format!("{rel} ({})", running.join(", "))));
        }
    }
    match candidates.len() {
        1 => Ok(candidates.remove(0).0),
        0 => Err(Error::Usage(format!(
            "no APPROVED plan in {PLANS_DIR}/ has a ticket IN PROGRESS; pass --plan <file>{}",
            list("APPROVED plans", &approved)
        ))),
        _ => {
            let names: Vec<String> = candidates.into_iter().map(|(_, n)| n).collect();
            Err(Error::Usage(format!(
                "more than one APPROVED plan has a ticket IN PROGRESS; pass --plan <file>{}",
                list("candidates", &names)
            )))
        }
    }
}

fn list(title: &str, items: &[String]) -> String {
    if items.is_empty() {
        String::new()
    } else {
        format!("\n{title}:\n  {}", items.join("\n  "))
    }
}

fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .display()
        .to_string()
}

/// `ticket` must look like `T<n>` and be in the plan's tickets table.
fn check_ticket(root: &Path, plan: &Path, ticket: &str) -> Result<()> {
    let valid = ticket
        .strip_prefix('T')
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    if !valid {
        return Err(Error::Usage(format!(
            "invalid ticket `{ticket}` (expected e.g. T4)"
        )));
    }
    let origin = plan.display().to_string();
    let text = fs::read_to_string(plan)
        .map_err(|e| Error::Usage(format!("{origin}: cannot read plan: {e}")))?;
    let known = plan_metrics::tickets(&text, &origin)?;
    if known.iter().any(|t| t.id == ticket) {
        Ok(())
    } else {
        Err(Error::Usage(format!(
            "{}: ticket {ticket} is not in the ## Tickets table",
            relative(root, plan)
        )))
    }
}

// ---- start / stop -------------------------------------------------------------

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    open: Vec<Open>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Open {
    plan: String,
    ticket: String,
    start: String,
}

fn state_path(root: &Path) -> PathBuf {
    root.join(STATE_DIR).join(STATE_FILE)
}

fn load_state(root: &Path) -> Result<State> {
    let path = state_path(root);
    match fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text)
            .map_err(|e| Error::Usage(format!("{}: invalid state file: {e}", path.display()))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(State::default()),
        Err(e) => Err(e.into()),
    }
}

fn save_state(root: &Path, state: &State) -> Result<()> {
    let dir = root.join(STATE_DIR);
    fs::create_dir_all(&dir)?;
    let ignore = dir.join(".gitignore");
    if !ignore.exists() {
        fs::write(&ignore, "*\n")?;
    }
    let path = state_path(root);
    let tmp = dir.join(format!(".{STATE_FILE}.tmp"));
    let mut text = serde_json::to_string_pretty(state)
        .map_err(|e| Error::Failure(format!("cannot encode state: {e}")))?;
    text.push('\n');
    let mut file = fs::File::create(&tmp)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    fs::rename(&tmp, &path)?;
    Ok(())
}

fn start(root: &Path, env: &Env, ticket: &str, plan: Option<&Path>) -> Result<()> {
    let plan = select_plan(root, plan)?;
    check_ticket(root, &plan, ticket)?;
    let rel = relative(root, &plan);
    let mut state = load_state(root)?;
    if let Some(open) = state
        .open
        .iter()
        .find(|o| o.plan == rel && o.ticket == ticket)
    {
        println!(
            "{ticket} already started at {} ({rel}); keeping that start",
            open.start
        );
        return Ok(());
    }
    let start = usage::format_timestamp(env.now_ms);
    state.open.push(Open {
        plan: rel.clone(),
        ticket: ticket.to_owned(),
        start: start.clone(),
    });
    save_state(root, &state)?;
    println!("started  {ticket} at {start} ({rel})");
    Ok(())
}

fn stop(
    root: &Path,
    env: &Env,
    ticket: &str,
    plan: Option<&Path>,
    commit: Option<&str>,
) -> Result<()> {
    let plan = select_plan(root, plan)?;
    check_ticket(root, &plan, ticket)?;
    let rel = relative(root, &plan);
    let mut state = load_state(root)?;
    let Some(pos) = state
        .open
        .iter()
        .position(|o| o.plan == rel && o.ticket == ticket)
    else {
        return Err(Error::Blocked(format!(
            "{ticket} was not started for {rel}; run `firespecs metrics start {ticket}` first, \
             or record a past window with `firespecs metrics record {ticket} --from <ISO> --to <ISO>`"
        )));
    };
    let start_ms = usage::parse_timestamp(&state.open[pos].start)?;
    if env.now_ms < start_ms {
        return Err(Error::Usage(format!(
            "{ticket} starts in the future ({}); check the system clock",
            state.open[pos].start
        )));
    }
    let window = Window {
        start_ms,
        end_ms: env.now_ms,
    };
    measure_and_write(root, env, &plan, ticket, window, commit)?;
    state.open.remove(pos);
    save_state(root, &state)
}

// ---- measuring ------------------------------------------------------------------

fn load_config(root: &Path) -> Result<Config> {
    let path = root.join(CONFIG_FILE);
    if path.exists() {
        Config::load(&path)
    } else {
        Ok(Config::default())
    }
}

fn head_commit(root: &Path) -> Result<Commit> {
    let out = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(root)
        .output();
    match out {
        Ok(o) if o.status.success() => Commit::new(&String::from_utf8_lossy(&o.stdout)),
        _ => Err(Error::Blocked(
            "cannot read the HEAD commit; pass --commit <hash>".to_owned(),
        )),
    }
}

fn measure_and_write(
    root: &Path,
    env: &Env,
    plan: &Path,
    ticket: &str,
    window: Window,
    commit: Option<&str>,
) -> Result<()> {
    let config = load_config(root)?;
    let commit = match commit {
        Some(hash) => Commit::new(hash)?,
        None => head_commit(root)?,
    };
    let dirs = usage::claude_dirs(&config, env.claude_config_dir.clone(), env.home.clone());
    let collected = usage::collect(&dirs, &usage::repo_roots(root), window)?;
    if collected.invalid_lines > 0 {
        eprintln!(
            "warning: skipped {} log line(s) that were not valid JSON",
            collected.invalid_lines
        );
    }
    let estimate = pricing::estimate(&collected, &pricing::prices(&config));
    for warning in estimate.warnings() {
        eprintln!("{warning}");
    }
    let row = MetricsRow {
        ticket: ticket.to_owned(),
        elapsed: Elapsed(window.secs()),
        tokens: Tokens(collected.total_tokens()),
        cost: estimate.cost,
        commit,
    };
    plan_metrics::write_file(plan, &row)?;
    println!(
        "recorded {ticket}: {} · {} tokens · {} (estimate) · commit {} → {}",
        row.elapsed,
        row.tokens,
        row.cost,
        row.commit,
        relative(root, plan)
    );
    println!(
        "         window {} – {} · {} message(s) from {} log file(s)",
        usage::format_timestamp(window.start_ms),
        usage::format_timestamp(window.end_ms),
        collected.messages,
        collected.files
    );
    Ok(())
}

// ---- show -------------------------------------------------------------------------

fn show(root: &Path, plan: Option<&Path>) -> Result<()> {
    let plan = select_plan(root, plan)?;
    let rel = relative(root, &plan);
    let Some(rows) = plan_metrics::read_file(&plan)? else {
        println!("{rel}: no {} section yet", plan_metrics::HEADING);
        return Ok(());
    };
    let total = MetricsTotal::of(&rows);
    let mut table: Vec<[String; 5]> = vec![plan_metrics::COLUMNS.map(str::to_owned)];
    for r in &rows {
        table.push([
            r.ticket.clone(),
            r.elapsed.to_string(),
            r.tokens.to_string(),
            r.cost.to_string(),
            r.commit.to_string(),
        ]);
    }
    table.push([
        "Total".to_owned(),
        total.elapsed.to_string(),
        total.tokens.to_string(),
        total.cost.to_string(),
        String::new(),
    ]);
    let widths: Vec<usize> = (0..5)
        .map(|c| {
            table
                .iter()
                .map(|r| r[c].chars().count())
                .max()
                .unwrap_or(0)
        })
        .collect();
    println!("{rel}");
    for row in &table {
        let line: Vec<String> = row
            .iter()
            .zip(&widths)
            .map(|(cell, w)| format!("{cell:<w$}"))
            .collect();
        println!("{}", line.join("  ").trim_end());
    }
    println!("Custo (USD) is an estimate at API list prices; subscription plans are not billed per token.");
    Ok(())
}

/// Sum of a plan's metrics rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetricsTotal {
    pub elapsed: Elapsed,
    pub tokens: Tokens,
    /// `Cost::Unknown` when any row's cost is unknown.
    pub cost: Cost,
}

impl MetricsTotal {
    pub fn of(rows: &[MetricsRow]) -> Self {
        let cost = rows.iter().try_fold(0u64, |acc, r| match r.cost {
            Cost::Cents(c) => Some(acc + c),
            Cost::Unknown => None,
        });
        Self {
            elapsed: Elapsed(rows.iter().map(|r| r.elapsed.secs()).sum()),
            tokens: Tokens(rows.iter().map(|r| r.tokens.0).sum()),
            cost: cost.map_or(Cost::Unknown, Cost::Cents),
        }
    }
}
