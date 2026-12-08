//! Token usage from Claude Code session logs.
//!
//! Claude Code writes one JSON object per line to
//! `<config>/projects/<project>/<session>.jsonl`, and sub-agents to
//! `<session>/subagents/*.jsonl`. Assistant entries carry `timestamp`, `cwd`
//! and `message.{id, model, usage}`. The same message is often logged more
//! than once with identical usage, so messages are counted once per id.
//!
//! Only counts, model names and times are read: the structs below have no
//! field for message content, so prompts and replies are never kept.

use std::collections::{BTreeMap, HashSet};
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;

use crate::config::Config;
use crate::error::{Error, Result};

/// Tokens of one model.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ModelUsage {
    pub input: u64,
    pub output: u64,
    pub cache_write_5m: u64,
    pub cache_write_1h: u64,
    pub cache_read: u64,
}

impl ModelUsage {
    /// Every token kind added up.
    pub fn total(&self) -> u64 {
        self.input + self.output + self.cache_write_5m + self.cache_write_1h + self.cache_read
    }

    fn add(&mut self, u: &RawUsage) {
        self.input += u.input_tokens;
        self.output += u.output_tokens;
        self.cache_read += u.cache_read_input_tokens;
        match &u.cache_creation {
            Some(split) => {
                self.cache_write_5m += split.ephemeral_5m_input_tokens;
                self.cache_write_1h += split.ephemeral_1h_input_tokens;
            }
            // Older logs only have the total: Claude Code's default cache is 5 min.
            None => self.cache_write_5m += u.cache_creation_input_tokens,
        }
    }
}

/// Usage collected for a window.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Collected {
    /// Tokens per model name.
    pub by_model: BTreeMap<String, ModelUsage>,
    /// Distinct messages counted.
    pub messages: u64,
    /// Log files read.
    pub files: u64,
    /// Lines that were not valid JSON (skipped).
    pub invalid_lines: u64,
}

impl Collected {
    /// All tokens of all models.
    pub fn total_tokens(&self) -> u64 {
        self.by_model.values().map(ModelUsage::total).sum()
    }
}

/// A closed time window, in milliseconds since the Unix epoch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    pub start_ms: i64,
    pub end_ms: i64,
}

impl Window {
    /// Window from two RFC 3339 timestamps (`2026-12-08T18:03:09Z`).
    pub fn parse(start: &str, end: &str) -> Result<Self> {
        let w = Self {
            start_ms: parse_timestamp(start)?,
            end_ms: parse_timestamp(end)?,
        };
        if w.end_ms < w.start_ms {
            return Err(Error::Usage(format!(
                "window ends before it starts: {start} > {end}"
            )));
        }
        Ok(w)
    }

    pub fn contains(&self, ms: i64) -> bool {
        (self.start_ms..=self.end_ms).contains(&ms)
    }

    /// Length in whole seconds.
    pub fn secs(&self) -> u64 {
        ((self.end_ms - self.start_ms) / 1000) as u64
    }
}

// ---- log entries (only the fields we need) ---------------------------------

#[derive(Deserialize)]
struct Entry {
    timestamp: Option<String>,
    cwd: Option<String>,
    message: Option<RawMessage>,
}

#[derive(Deserialize)]
struct RawMessage {
    id: Option<String>,
    model: Option<String>,
    usage: Option<RawUsage>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawUsage {
    input_tokens: u64,
    output_tokens: u64,
    cache_creation_input_tokens: u64,
    cache_read_input_tokens: u64,
    cache_creation: Option<CacheSplit>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct CacheSplit {
    ephemeral_5m_input_tokens: u64,
    ephemeral_1h_input_tokens: u64,
}

/// Sum the usage of messages inside `window` whose `cwd` is one of `roots`
/// (or below one), across every session log under `dirs`.
pub fn collect(dirs: &[PathBuf], roots: &[PathBuf], window: Window) -> Result<Collected> {
    let roots = expand_roots(roots);
    let mut seen = HashSet::new();
    let mut out = Collected::default();
    let mut files = Vec::new();
    for dir in dirs {
        find_logs(&dir.join("projects"), 0, &mut files);
    }
    files.sort();
    files.dedup();
    for file in files {
        let Ok(handle) = File::open(&file) else {
            continue;
        };
        out.files += 1;
        for line in BufReader::new(handle).lines() {
            let Ok(line) = line else { break };
            if line.trim().is_empty() {
                continue;
            }
            let entry: Entry = match serde_json::from_str(&line) {
                Ok(e) => e,
                Err(_) => {
                    out.invalid_lines += 1;
                    continue;
                }
            };
            let Some(msg) = entry.message else { continue };
            let Some(usage) = msg.usage else { continue };
            let Some(ms) = entry
                .timestamp
                .as_deref()
                .and_then(|t| parse_timestamp(t).ok())
            else {
                continue;
            };
            if !window.contains(ms) {
                continue;
            }
            let Some(cwd) = entry.cwd.as_deref() else {
                continue;
            };
            if !roots.iter().any(|r| Path::new(cwd).starts_with(r)) {
                continue;
            }
            if let Some(id) = &msg.id {
                if !seen.insert(id.clone()) {
                    continue;
                }
            }
            let model = msg.model.unwrap_or_else(|| "unknown".to_owned());
            out.by_model.entry(model).or_default().add(&usage);
            out.messages += 1;
        }
    }
    Ok(out)
}

/// `*.jsonl` files under `dir`, a few levels deep (project, session, subagents).
fn find_logs(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    if depth > 3 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        match entry.file_type() {
            Ok(t) if t.is_dir() => find_logs(&path, depth + 1, out),
            Ok(t) if t.is_file() && path.extension().is_some_and(|e| e == "jsonl") => {
                out.push(path)
            }
            _ => {}
        }
    }
}

/// Roots as given plus their canonical forms, so symlinked paths match.
fn expand_roots(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for r in roots {
        out.push(r.clone());
        if let Ok(c) = r.canonicalize() {
            if &c != r {
                out.push(c);
            }
        }
    }
    out
}

/// Claude Code configuration directories to read: `CLAUDE_CONFIG_DIR` when
/// set, else `~/.claude`, then `[metrics] claude_dirs`. Duplicates removed.
pub fn claude_dirs(
    config: &Config,
    config_dir_env: Option<OsString>,
    home: Option<PathBuf>,
) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    match config_dir_env.filter(|v| !v.is_empty()) {
        Some(dir) => dirs.push(PathBuf::from(dir)),
        None => {
            if let Some(home) = &home {
                dirs.push(home.join(".claude"));
            }
        }
    }
    for extra in &config.metrics.claude_dirs {
        let path = match (extra.strip_prefix("~/"), &home) {
            (Some(rest), Some(home)) => home.join(rest),
            _ if extra == "~" => home.clone().unwrap_or_else(|| PathBuf::from(extra)),
            _ => PathBuf::from(extra),
        };
        if !dirs.contains(&path) {
            dirs.push(path);
        }
    }
    dirs
}

/// The repository at `root` and all its worktrees (`git worktree list`).
/// Falls back to `root` alone when Git is unavailable.
pub fn repo_roots(root: &Path) -> Vec<PathBuf> {
    let out = Command::new("git")
        .args(["worktree", "list", "--porcelain"])
        .current_dir(root)
        .output();
    let mut roots: Vec<PathBuf> = match out {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout)
            .lines()
            .filter_map(|l| l.strip_prefix("worktree "))
            .map(PathBuf::from)
            .collect(),
        _ => Vec::new(),
    };
    if roots.is_empty() {
        roots.push(root.to_path_buf());
    }
    roots
}

/// RFC 3339 UTC timestamp, to the second, for milliseconds since the Unix
/// epoch: `2026-12-08T18:03:09Z`.
pub fn format_timestamp(ms: i64) -> String {
    let secs = ms.div_euclid(1000);
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// Milliseconds since the Unix epoch for an RFC 3339 timestamp with `Z` or a
/// `±HH:MM` offset, e.g. `2026-12-08T15:38:34.331Z`.
pub fn parse_timestamp(s: &str) -> Result<i64> {
    let bad = || {
        Error::Usage(format!(
            "invalid timestamp `{s}` (expected e.g. 2026-12-08T18:03:09Z)"
        ))
    };
    let b = s.as_bytes();
    if b.len() < 20
        || b[4] != b'-'
        || b[7] != b'-'
        || !matches!(b[10], b'T' | b't')
        || b[13] != b':'
        || b[16] != b':'
    {
        return Err(bad());
    }
    let num = |r: std::ops::Range<usize>| -> Result<i64> {
        let part = s.get(r).ok_or_else(bad)?;
        if part.bytes().all(|c| c.is_ascii_digit()) {
            part.parse().map_err(|_| bad())
        } else {
            Err(bad())
        }
    };
    let (y, mo, d, h, mi, se) = (
        num(0..4)?,
        num(5..7)?,
        num(8..10)?,
        num(11..13)?,
        num(14..16)?,
        num(17..19)?,
    );
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || se > 60 {
        return Err(bad());
    }
    let mut rest = &s[19..];
    let mut millis = 0;
    if let Some(frac) = rest.strip_prefix('.') {
        let digits = frac.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 {
            return Err(bad());
        }
        let ms: String = frac[..digits]
            .chars()
            .chain("000".chars())
            .take(3)
            .collect();
        millis = ms.parse::<i64>().map_err(|_| bad())?;
        rest = &frac[digits..];
    }
    let offset_min = match rest {
        "Z" | "z" => 0,
        o if o.len() == 6 && (o.starts_with('+') || o.starts_with('-')) && &o[3..4] == ":" => {
            let oh: i64 = o[1..3].parse().map_err(|_| bad())?;
            let om: i64 = o[4..6].parse().map_err(|_| bad())?;
            let sign = if o.starts_with('-') { -1 } else { 1 };
            sign * (oh * 60 + om)
        }
        _ => return Err(bad()),
    };
    let days = days_from_civil(y, mo, d);
    Ok(((days * 86_400 + h * 3600 + mi * 60 + se - offset_min * 60) * 1000) + millis)
}

/// Days since 1970-01-01 for a proleptic Gregorian date (H. Hinnant's algorithm).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}
