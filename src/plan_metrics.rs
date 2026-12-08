//! The `## Métricas` section of a plan: one row per ticket with elapsed time,
//! tokens, estimated cost and commit.
//!
//! ```text
//! ## Métricas
//!
//! | # | Tempo | Tokens | Custo (USD) | Commit |
//! | --- | --- | --- | --- | --- |
//! | T1 | 1h 02m 03s | 1.234.567 | ~$3.40 | a1b2c3d |
//! ```
//!
//! Writing a row touches only that row (or inserts the section); every other
//! byte of the plan, line endings included, stays as it was.

use std::fmt;
use std::fs;
use std::path::Path;

use crate::error::{Error, Result};

/// Heading of the metrics section.
pub const HEADING: &str = "## Métricas";

/// Column names, in order.
pub const COLUMNS: [&str; 5] = ["#", "Tempo", "Tokens", "Custo (USD)", "Commit"];

pub(crate) const TICKETS_HEADING: &str = "## Tickets";

/// Elapsed wall-clock time, shown as `Xh MMm SSs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Elapsed(pub u64);

impl Elapsed {
    pub fn secs(self) -> u64 {
        self.0
    }

    fn parse(s: &str) -> Option<Self> {
        let (h, rest) = s.split_once("h ")?;
        let (m, rest) = rest.split_once("m ")?;
        let sec = rest.strip_suffix('s')?;
        if m.len() != 2 || sec.len() != 2 || !all_digits(h) || !all_digits(m) || !all_digits(sec) {
            return None;
        }
        let (h, m, sec): (u64, u64, u64) = (h.parse().ok()?, m.parse().ok()?, sec.parse().ok()?);
        (m < 60 && sec < 60).then_some(Self(h * 3600 + m * 60 + sec))
    }
}

impl fmt::Display for Elapsed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = self.0;
        write!(f, "{}h {:02}m {:02}s", s / 3600, s / 60 % 60, s % 60)
    }
}

/// Token count, shown with `.` as the thousands separator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tokens(pub u64);

impl Tokens {
    fn parse(s: &str) -> Option<Self> {
        let groups: Vec<&str> = s.split('.').collect();
        let (first, rest) = groups.split_first()?;
        let ok = (1..=3).contains(&first.len())
            && all_digits(first)
            && (rest.is_empty() || !first.starts_with('0'))
            && rest.iter().all(|g| g.len() == 3 && all_digits(g));
        ok.then(|| s.replace('.', "").parse().ok().map(Self))
            .flatten()
    }
}

impl fmt::Display for Tokens {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let digits = self.0.to_string();
        let mut out = String::new();
        for (i, c) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i).is_multiple_of(3) {
                out.push('.');
            }
            out.push(c);
        }
        f.write_str(&out)
    }
}

/// Estimated cost in US cents, or unknown when a model has no price.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cost {
    /// Shown as `~$D.CC`.
    Cents(u64),
    /// Shown as `?`.
    Unknown,
}

impl Cost {
    fn parse(s: &str) -> Option<Self> {
        if s == "?" {
            return Some(Cost::Unknown);
        }
        let (d, c) = s.strip_prefix("~$")?.split_once('.')?;
        if d.is_empty() || c.len() != 2 || !all_digits(d) || !all_digits(c) {
            return None;
        }
        Some(Cost::Cents(
            d.parse::<u64>().ok()? * 100 + c.parse::<u64>().ok()?,
        ))
    }
}

impl fmt::Display for Cost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Cost::Cents(c) => write!(f, "~${}.{:02}", c / 100, c % 100),
            Cost::Unknown => f.write_str("?"),
        }
    }
}

/// Abbreviated commit hash: exactly 7 lowercase hex digits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit(String);

impl Commit {
    /// Take the first 7 characters of a full or short hash.
    pub fn new(hash: &str) -> Result<Self> {
        let short: String = hash.trim().chars().take(7).collect();
        Self::parse(&short)
            .ok_or_else(|| Error::Usage(format!("invalid commit hash `{}`", hash.trim())))
    }

    fn parse(s: &str) -> Option<Self> {
        let ok = s.len() == 7 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        ok.then(|| Self(s.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Commit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// One ticket's metrics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetricsRow {
    pub ticket: String,
    pub elapsed: Elapsed,
    pub tokens: Tokens,
    pub cost: Cost,
    pub commit: Commit,
}

impl MetricsRow {
    fn to_line(&self) -> String {
        format!(
            "| {} | {} | {} | {} | {} |",
            self.ticket, self.elapsed, self.tokens, self.cost, self.commit
        )
    }
}

/// Rows of the metrics section; `None` when the plan has no such section.
pub fn read(text: &str, origin: &str) -> Result<Option<Vec<MetricsRow>>> {
    let lines = Lines::new(text);
    let tickets = ticket_ids(&lines, origin)?;
    Ok(match find_table(&lines, origin)? {
        Some(table) => Some(parse_rows(&lines, &table, &tickets, origin)?),
        None => None,
    })
}

/// Read the metrics section of the plan at `path`.
pub fn read_file(path: &Path) -> Result<Option<Vec<MetricsRow>>> {
    let origin = path.display().to_string();
    read(&read_plan(path)?, &origin)
}

/// Return `text` with `row` written: an existing row for the ticket is
/// replaced, otherwise the row is inserted in ticket order, creating the
/// section after `## Tickets` when needed.
pub fn upsert(text: &str, origin: &str, row: &MetricsRow) -> Result<String> {
    let lines = Lines::new(text);
    let tickets = ticket_ids(&lines, origin)?;
    if !tickets.contains(&row.ticket) {
        return Err(Error::Usage(format!(
            "{origin}: ticket {} is not in the {TICKETS_HEADING} table",
            row.ticket
        )));
    }
    let eol = lines.eol();
    let new_line = format!("{}{eol}", row.to_line());

    let Some(table) = find_table(&lines, origin)? else {
        return insert_section(&lines, origin, &new_line, eol);
    };
    let rows = parse_rows(&lines, &table, &tickets, origin)?;
    let mut out = lines.clone_parts();
    if let Some(pos) = rows.iter().position(|r| r.ticket == row.ticket) {
        let idx = table.first_row + pos;
        out[idx] = format!("{}{}", row.to_line(), lines.ending(idx));
    } else {
        let after = rows
            .iter()
            .position(|r| ticket_number(&r.ticket) > ticket_number(&row.ticket))
            .unwrap_or(rows.len());
        let idx = table.first_row + after;
        if idx == lines.len() && !lines.ends_with_newline() {
            // The table ends the file without a final newline: give the last
            // row one so the new row starts on its own line.
            if let Some(last) = out.last_mut() {
                last.push_str(eol);
            }
        }
        out.insert(idx, new_line);
    }
    Ok(out.concat())
}

/// Write `row` into the plan at `path` atomically (temporary file + rename).
pub fn write_file(path: &Path, row: &MetricsRow) -> Result<()> {
    let origin = path.display().to_string();
    let updated = upsert(&read_plan(path)?, &origin, row)?;
    crate::fsutil::write_atomic(path, updated.as_bytes())
}

fn read_plan(path: &Path) -> Result<String> {
    fs::read_to_string(path)
        .map_err(|err| Error::Usage(format!("{}: cannot read plan: {err}", path.display())))
}

// ---- line handling ---------------------------------------------------------

/// The plan split into lines that keep their endings, so joining them gives
/// back the exact input.
pub(crate) struct Lines<'a> {
    parts: Vec<&'a str>,
}

impl<'a> Lines<'a> {
    pub(crate) fn new(text: &'a str) -> Self {
        Self {
            parts: text.split_inclusive('\n').collect(),
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.parts.len()
    }

    /// Line content without its ending.
    pub(crate) fn content(&self, i: usize) -> &'a str {
        let p = self.parts[i];
        p.strip_suffix('\n')
            .map(|p| p.strip_suffix('\r').unwrap_or(p))
            .unwrap_or(p)
    }

    pub(crate) fn ending(&self, i: usize) -> &'a str {
        &self.parts[i][self.content(i).len()..]
    }

    /// Line ending used by the file: CRLF when its first line ends so.
    pub(crate) fn eol(&self) -> &'static str {
        match self.parts.first() {
            Some(p) if p.ends_with("\r\n") => "\r\n",
            _ => "\n",
        }
    }

    pub(crate) fn ends_with_newline(&self) -> bool {
        self.parts.last().is_none_or(|p| p.ends_with('\n'))
    }

    pub(crate) fn clone_parts(&self) -> Vec<String> {
        self.parts.iter().map(|p| (*p).to_owned()).collect()
    }

    pub(crate) fn heading(&self, name: &str) -> Option<usize> {
        (0..self.len()).find(|&i| self.content(i).trim_end() == name)
    }

    /// Index of the next `## ` heading after `from`, or the end.
    pub(crate) fn section_end(&self, from: usize) -> usize {
        (from + 1..self.len())
            .find(|&i| self.content(i).starts_with("## "))
            .unwrap_or(self.len())
    }
}

fn cells(line: &str) -> Vec<String> {
    let t = line.trim();
    let t = t.strip_prefix('|').unwrap_or(t);
    let t = t.strip_suffix('|').unwrap_or(t);
    t.split('|').map(|c| c.trim().to_owned()).collect()
}

fn is_table_line(line: &str) -> bool {
    line.trim_start().starts_with('|')
}

fn all_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn ticket_number(id: &str) -> u64 {
    id.trim_start_matches('T').parse().unwrap_or(u64::MAX)
}

pub(crate) fn is_ticket_id(s: &str) -> bool {
    s.strip_prefix('T').is_some_and(all_digits)
}

fn line_err(origin: &str, i: usize, msg: impl fmt::Display) -> Error {
    Error::Usage(format!("{origin}:{}: {msg}", i + 1))
}

/// Ticket IDs from the first column of the `## Tickets` table.
fn ticket_ids(lines: &Lines, origin: &str) -> Result<Vec<String>> {
    Ok(ticket_rows(lines, origin)?
        .into_iter()
        .map(|t| t.id)
        .collect())
}

/// A row of the `## Tickets` table: its id, its `Status` cell and the ticket
/// ids its `Blocked by` cell names (empty when the table has no such column).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ticket {
    pub id: String,
    pub status: String,
    pub blocked_by: Vec<String>,
}

impl Ticket {
    /// Whether the status cell starts with `IN PROGRESS`.
    pub fn in_progress(&self) -> bool {
        self.status.starts_with("IN PROGRESS")
    }

    /// Whether the status cell starts with `COMPLETE`.
    pub fn complete(&self) -> bool {
        self.status.starts_with("COMPLETE")
    }
}

/// The ticket ids (`T3`) named in a `Blocked by` cell such as `T2, T4` or `—`.
fn blocker_ids(cell: &str) -> Vec<String> {
    cell.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| is_ticket_id(w))
        .map(str::to_owned)
        .collect()
}

/// Tickets of the plan, in table order.
pub fn tickets(text: &str, origin: &str) -> Result<Vec<Ticket>> {
    ticket_rows(&Lines::new(text), origin)
}

/// The plan's slug, from its `Slug: \`…\`` line.
pub fn plan_slug(text: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let v = l.strip_prefix("Slug:")?.trim();
        let v = v.strip_prefix('`')?.split('`').next()?;
        (!v.is_empty()).then(|| v.to_owned())
    })
}

/// Value of the plan's `Status:` line, if any (`APPROVED 2026-12-08 (…)`).
pub fn plan_status(text: &str) -> Option<&str> {
    text.lines()
        .find_map(|l| l.strip_prefix("Status:"))
        .map(str::trim)
}

fn ticket_rows(lines: &Lines, origin: &str) -> Result<Vec<Ticket>> {
    let start = lines
        .heading(TICKETS_HEADING)
        .ok_or_else(|| Error::Usage(format!("{origin}: no {TICKETS_HEADING} section")))?;
    let end = lines.section_end(start);
    let mut rows = Vec::new();
    let mut seen_header = false;
    let mut blocked_col = None;
    for i in start + 1..end {
        let line = lines.content(i);
        if !is_table_line(line) {
            if seen_header {
                break;
            }
            continue;
        }
        let row = cells(line);
        let first = row.first().cloned().unwrap_or_default();
        if !seen_header {
            seen_header = true;
            blocked_col = row
                .iter()
                .position(|c| c.eq_ignore_ascii_case("Blocked by"));
        } else if is_ticket_id(&first) {
            let status = row.last().cloned().unwrap_or_default();
            let blocked_by = blocked_col
                .and_then(|c| row.get(c))
                .map(|c| blocker_ids(c))
                .unwrap_or_default();
            rows.push(Ticket {
                id: first,
                status,
                blocked_by,
            });
        }
    }
    Ok(rows)
}

/// Location of the metrics table: the header line and the first data row.
struct Table {
    first_row: usize,
    end: usize,
}

fn find_table(lines: &Lines, origin: &str) -> Result<Option<Table>> {
    let Some(start) = lines.heading(HEADING) else {
        return Ok(None);
    };
    if let Some(dup) = (start + 1..lines.len()).find(|&i| lines.content(i).trim_end() == HEADING) {
        return Err(line_err(origin, dup, format!("second {HEADING} section")));
    }
    let end = lines.section_end(start);
    let header = (start + 1..end)
        .find(|&i| !lines.content(i).trim().is_empty())
        .filter(|&i| is_table_line(lines.content(i)))
        .ok_or_else(|| line_err(origin, start, format!("{HEADING} has no table")))?;
    let got = cells(lines.content(header));
    if got != COLUMNS {
        return Err(line_err(
            origin,
            header,
            format!(
                "expected columns {}, found {}",
                COLUMNS.join(" | "),
                got.join(" | ")
            ),
        ));
    }
    let sep = header + 1;
    let sep_ok = sep < end
        && is_table_line(lines.content(sep))
        && cells(lines.content(sep)).len() == COLUMNS.len()
        && cells(lines.content(sep))
            .iter()
            .all(|c| !c.is_empty() && c.chars().all(|ch| matches!(ch, '-' | ':')));
    if !sep_ok {
        return Err(line_err(
            origin,
            sep.min(end.saturating_sub(1)),
            "missing table separator row",
        ));
    }
    let first_row = sep + 1;
    let table_end = (first_row..end)
        .find(|&i| !is_table_line(lines.content(i)))
        .unwrap_or(end);
    Ok(Some(Table {
        first_row,
        end: table_end,
    }))
}

fn parse_rows(
    lines: &Lines,
    table: &Table,
    tickets: &[String],
    origin: &str,
) -> Result<Vec<MetricsRow>> {
    let mut rows: Vec<MetricsRow> = Vec::new();
    for i in table.first_row..table.end {
        let c = cells(lines.content(i));
        if c.len() != COLUMNS.len() {
            return Err(line_err(
                origin,
                i,
                format!("expected {} cells, found {}", COLUMNS.len(), c.len()),
            ));
        }
        let field =
            |idx: usize, what: &str| line_err(origin, i, format!("invalid {what} `{}`", c[idx]));
        let ticket = c[0].clone();
        if !is_ticket_id(&ticket) {
            return Err(field(0, "ticket"));
        }
        if !tickets.contains(&ticket) {
            return Err(line_err(
                origin,
                i,
                format!("ticket {ticket} is not in the {TICKETS_HEADING} table"),
            ));
        }
        if rows.iter().any(|r| r.ticket == ticket) {
            return Err(line_err(origin, i, format!("duplicate row for {ticket}")));
        }
        rows.push(MetricsRow {
            elapsed: Elapsed::parse(&c[1])
                .ok_or_else(|| field(1, "Tempo (expected `Xh MMm SSs`)"))?,
            tokens: Tokens::parse(&c[2])
                .ok_or_else(|| field(2, "Tokens (expected `1.234.567`)"))?,
            cost: Cost::parse(&c[3]).ok_or_else(|| field(3, "Custo (expected `~$3.40` or `?`)"))?,
            commit: Commit::parse(&c[4])
                .ok_or_else(|| field(4, "Commit (expected 7 hex digits)"))?,
            ticket,
        });
    }
    Ok(rows)
}

/// Insert a new metrics section, holding `row_line`, right after the
/// `## Tickets` section.
fn insert_section(lines: &Lines, origin: &str, row_line: &str, eol: &str) -> Result<String> {
    let start = lines
        .heading(TICKETS_HEADING)
        .ok_or_else(|| Error::Usage(format!("{origin}: no {TICKETS_HEADING} section")))?;
    let mut at = lines.section_end(start);
    // The queue (`## Fila`) sits right after the tickets; the metrics come after it.
    if at < lines.len() && lines.content(at).trim_end() == crate::queue::HEADING {
        at = lines.section_end(at);
    }
    let header = format!("| {} |", COLUMNS.join(" | "));
    let sep = format!("|{}", " --- |".repeat(COLUMNS.len()));
    let mut out = lines.clone_parts();
    let mut block = format!("{HEADING}{eol}{eol}{header}{eol}{sep}{eol}{row_line}");
    if at < lines.len() {
        // A heading follows: keep a blank line between the table and it.
        block.push_str(eol);
    } else {
        // End of file: make sure the section starts after a blank line.
        if let Some(last) = out.last_mut() {
            if !last.ends_with('\n') {
                last.push_str(eol);
            }
        }
        if out.last().is_some_and(|l| !l.trim().is_empty()) {
            block.insert_str(0, eol);
        }
    }
    out.insert(at, block);
    Ok(out.concat())
}
