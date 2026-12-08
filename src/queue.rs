//! `firespecs ticket`: the execution queue of a plan, kept in its `## Fila`
//! section.
//!
//! ```text
//! ## Fila
//!
//! 1. T3 — aprovado 2026-12-08
//! 2. T5 — aprovado 2026-12-08
//! ```
//!
//! Approving a ticket queues it, `move` reorders the queue and `unapprove`
//! takes a ticket out. A queued ticket never comes before a queued ticket it is
//! blocked by, unless that blocker is `COMPLETE`. Only the `## Fila` section
//! changes; when the queue empties, the section goes away.

use std::fs;
use std::path::Path;

use crate::error::{Error, Result};
use crate::fsutil;
use crate::plan;
use crate::plan_metrics::{self, is_ticket_id, Lines, Ticket, TICKETS_HEADING};

/// Heading of the queue section.
pub const HEADING: &str = "## Fila";

/// One queued ticket and the date it was approved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub ticket: String,
    pub approved: String,
}

/// What a queue command did. Both carry the queue as it now stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Changed(Vec<Entry>),
    /// Nothing to do; the reason says why.
    Unchanged(String, Vec<Entry>),
}

/// `T3` from `T3` or `t3`; anything else is a usage error.
pub fn ticket_id(s: &str) -> Result<String> {
    let id = s.trim().to_ascii_uppercase();
    if is_ticket_id(&id) {
        Ok(id)
    } else {
        Err(Error::Usage(format!(
            "`{s}` is not a ticket id (expected T1, T2…)"
        )))
    }
}

/// The queue of the plan text, in order. A line in `## Fila` that is not a
/// numbered ticket (`1. T3 …`) is an error, so nothing is dropped silently.
pub fn read(text: &str, origin: &str) -> Result<Vec<Entry>> {
    let lines = Lines::new(text);
    let Some(start) = lines.heading(HEADING) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for i in start + 1..lines.section_end(start) {
        let line = lines.content(i).trim();
        if line.is_empty() {
            continue;
        }
        let entry = parse_item(line).ok_or_else(|| {
            Error::Usage(format!(
                "{origin}:{}: expected `N. T# — aprovado <date>` in {HEADING}, found `{line}`",
                i + 1
            ))
        })?;
        if out.iter().any(|e: &Entry| e.ticket == entry.ticket) {
            return Err(Error::Usage(format!(
                "{origin}:{}: {} is in {HEADING} twice",
                i + 1,
                entry.ticket
            )));
        }
        out.push(entry);
    }
    Ok(out)
}

fn parse_item(line: &str) -> Option<Entry> {
    let (num, rest) = line.split_once(". ")?;
    if num.is_empty() || !num.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let rest = rest.trim();
    let id_len = rest
        .find(|c: char| !c.is_ascii_alphanumeric())
        .unwrap_or(rest.len());
    let ticket = &rest[..id_len];
    if !is_ticket_id(ticket) {
        return None;
    }
    let approved = rest[id_len..]
        .trim()
        .trim_start_matches('—')
        .trim()
        .strip_prefix("aprovado")
        .map(|d| d.trim().to_owned())
        .unwrap_or_default();
    Some(Entry {
        ticket: ticket.to_owned(),
        approved,
    })
}

fn item_line(pos: usize, e: &Entry) -> String {
    if e.approved.is_empty() {
        format!("{pos}. {}", e.ticket)
    } else {
        format!("{pos}. {} — aprovado {}", e.ticket, e.approved)
    }
}

/// `text` with its `## Fila` section holding `queue`: rewritten in place,
/// created right after the `## Tickets` section, or removed when `queue` is
/// empty. Everything outside the section is kept byte for byte.
pub fn write(text: &str, origin: &str, queue: &[Entry]) -> Result<String> {
    let lines = Lines::new(text);
    let eol = lines.eol();
    let items: String = queue
        .iter()
        .enumerate()
        .map(|(i, e)| format!("{}{eol}", item_line(i + 1, e)))
        .collect();
    let mut out = lines.clone_parts();

    if let Some(start) = lines.heading(HEADING) {
        let end = lines.section_end(start);
        let mut from = start;
        let replacement = if queue.is_empty() {
            // Take the blank line before the section too when it ends the
            // file, so adding then removing a queue gives the file back.
            if end == lines.len() && start > 0 && lines.content(start - 1).trim().is_empty() {
                from = start - 1;
            }
            String::new()
        } else {
            let mut block = format!("{HEADING}{eol}{eol}{items}");
            if end < lines.len() {
                block.push_str(eol);
            }
            block
        };
        out.splice(from..end, [replacement]);
        return Ok(out.concat());
    }

    if queue.is_empty() {
        return Ok(text.to_owned());
    }
    let tickets = lines
        .heading(TICKETS_HEADING)
        .ok_or_else(|| Error::Usage(format!("{origin}: no {TICKETS_HEADING} section")))?;
    let at = lines.section_end(tickets);
    let mut block = format!("{HEADING}{eol}{eol}{items}");
    if at < lines.len() {
        block.push_str(eol);
    } else {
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

/// Refuses a queue where a ticket comes before a queued blocker of its that is
/// not `COMPLETE`.
pub fn check_order(queue: &[Entry], tickets: &[Ticket]) -> Result<()> {
    for (i, e) in queue.iter().enumerate() {
        let Some(t) = tickets.iter().find(|t| t.id == e.ticket) else {
            continue;
        };
        for b in &t.blocked_by {
            let Some(j) = queue.iter().position(|q| &q.ticket == b) else {
                continue;
            };
            let done = tickets.iter().any(|k| &k.id == b && k.complete());
            if j > i && !done {
                let status = tickets
                    .iter()
                    .find(|k| &k.id == b)
                    .map(|k| k.status.as_str())
                    .unwrap_or("?");
                return Err(Error::Usage(format!(
                    "{} cannot come before {b}: {} is blocked by {b}, which is {status}. \
                     To change the dependency, edit `Blocked by` in the plan (with approval)",
                    e.ticket, e.ticket
                )));
            }
        }
    }
    Ok(())
}

fn require_approved(text: &str, origin: &str) -> Result<()> {
    match plan_metrics::plan_status(text) {
        Some(s) if s.starts_with("APPROVED") => Ok(()),
        Some(s) => Err(Error::Usage(format!(
            "{origin}: status is `{s}`; tickets can only be queued on an APPROVED plan"
        ))),
        None => Err(Error::Usage(format!("{origin}: no `Status:` line"))),
    }
}

fn find<'t>(tickets: &'t [Ticket], id: &str, origin: &str) -> Result<&'t Ticket> {
    tickets
        .iter()
        .find(|t| t.id == id)
        .ok_or_else(|| Error::Usage(format!("{origin}: no ticket {id} in {TICKETS_HEADING}")))
}

/// Queue ticket `id`, approved on `today`. It goes to the end of the queue,
/// or just before the first queued ticket it blocks.
pub fn approve(text: &str, origin: &str, id: &str, today: &str) -> Result<(String, Outcome)> {
    require_approved(text, origin)?;
    let tickets = plan_metrics::tickets(text, origin)?;
    let ticket = find(&tickets, id, origin)?;
    let mut queue = read(text, origin)?;
    if let Some(pos) = queue.iter().position(|e| e.ticket == id) {
        let why = format!("{id} is already in the queue at position {}", pos + 1);
        return Ok((text.to_owned(), Outcome::Unchanged(why, queue)));
    }
    let todo = ticket.status.starts_with("TO-DO") || ticket.status.starts_with("BLOCKED");
    if !todo {
        return Err(Error::Usage(format!(
            "{origin}: {id} is `{}`; only TO-DO or BLOCKED tickets can be approved",
            ticket.status
        )));
    }
    let at = queue
        .iter()
        .position(|e| {
            tickets
                .iter()
                .any(|t| t.id == e.ticket && t.blocked_by.iter().any(|b| b == id))
        })
        .unwrap_or(queue.len());
    queue.insert(
        at,
        Entry {
            ticket: id.to_owned(),
            approved: today.to_owned(),
        },
    );
    check_order(&queue, &tickets)?;
    Ok((write(text, origin, &queue)?, Outcome::Changed(queue)))
}

/// Move queued ticket `id` to position `to` (from 1).
pub fn move_to(text: &str, origin: &str, id: &str, to: usize) -> Result<(String, Outcome)> {
    require_approved(text, origin)?;
    let tickets = plan_metrics::tickets(text, origin)?;
    find(&tickets, id, origin)?;
    let mut queue = read(text, origin)?;
    let from = queue
        .iter()
        .position(|e| e.ticket == id)
        .ok_or_else(|| Error::Usage(format!("{id} is not in the queue; approve it first")))?;
    if to == 0 || to > queue.len() {
        return Err(Error::Usage(format!(
            "position {to} is outside the queue (1 to {})",
            queue.len()
        )));
    }
    if from + 1 == to {
        let why = format!("{id} is already at position {to}");
        return Ok((text.to_owned(), Outcome::Unchanged(why, queue)));
    }
    let entry = queue.remove(from);
    queue.insert(to - 1, entry);
    check_order(&queue, &tickets)?;
    Ok((write(text, origin, &queue)?, Outcome::Changed(queue)))
}

/// Take ticket `id` out of the queue.
pub fn unapprove(text: &str, origin: &str, id: &str) -> Result<(String, Outcome)> {
    let tickets = plan_metrics::tickets(text, origin)?;
    find(&tickets, id, origin)?;
    let mut queue = read(text, origin)?;
    let Some(pos) = queue.iter().position(|e| e.ticket == id) else {
        let why = format!("{id} is not in the queue");
        return Ok((text.to_owned(), Outcome::Unchanged(why, queue)));
    };
    queue.remove(pos);
    Ok((write(text, origin, &queue)?, Outcome::Changed(queue)))
}

/// The queue commands, as `run` receives them.
pub enum Action {
    Approve,
    Move(usize),
    Unapprove,
}

/// Apply `action` to ticket `ticket` of the plan at `file` (relative to
/// `root`) and print the queue. Writes atomically and only on a change; never
/// commits.
pub fn run(root: &Path, file: &Path, ticket: &str, action: Action) -> Result<()> {
    let path = plan::resolve(root, file)?;
    let origin = file.display().to_string();
    let id = ticket_id(ticket)?;
    let text = fs::read_to_string(&path)
        .map_err(|e| Error::Usage(format!("{origin}: cannot read plan: {e}")))?;
    let (updated, outcome) = match action {
        Action::Approve => approve(&text, &origin, &id, &plan::local_today())?,
        Action::Move(to) => move_to(&text, &origin, &id, to)?,
        Action::Unapprove => unapprove(&text, &origin, &id)?,
    };
    let (queue, changed) = match outcome {
        Outcome::Changed(q) => {
            fsutil::write_atomic(&path, updated.as_bytes())?;
            println!("updated the queue of {origin}");
            (q, true)
        }
        Outcome::Unchanged(why, q) => {
            println!("{why}; nothing changed");
            (q, false)
        }
    };
    if queue.is_empty() {
        println!("  (queue is empty)");
    }
    for (i, e) in queue.iter().enumerate() {
        println!("  {}", item_line(i + 1, e));
    }
    if changed {
        println!("not committed; commit it following AGENTS.md");
    }
    Ok(())
}
