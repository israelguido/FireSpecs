//! `firespecs plan`: actions on a plan file in `docs/plans/`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::{Error, Result};
use crate::fsutil;
use crate::metrics::PLANS_DIR;

/// Suffix every plan file has.
pub const PLAN_SUFFIX: &str = ".plan.md";

/// What `approve` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Approval {
    /// The `Status:` line was rewritten to this text.
    Approved(String),
    /// The plan was already approved; nothing changed. Holds its status.
    AlreadyApproved(String),
}

/// `text` with its `AWAITING APPROVAL` status line changed to
/// `Status: APPROVED <today> (nenhum ticket iniciado)`. Only that line
/// changes, line ending included. `origin` names the plan in errors.
pub fn approve_text(text: &str, origin: &str, today: &str) -> Result<(String, Approval)> {
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let content = line.trim_end_matches(['\n', '\r']);
        if let Some(value) = content.strip_prefix("Status:") {
            let value = value.trim();
            if value.starts_with("AWAITING APPROVAL") {
                let new = format!("Status: APPROVED {today} (nenhum ticket iniciado)");
                let ending = &line[content.len()..];
                let out = format!(
                    "{}{new}{ending}{}",
                    &text[..offset],
                    &text[offset + line.len()..]
                );
                return Ok((out, Approval::Approved(new)));
            }
            if value.starts_with("APPROVED") {
                return Ok((text.to_owned(), Approval::AlreadyApproved(value.to_owned())));
            }
            return Err(Error::Usage(format!(
                "{origin}: status is `{value}`; only an AWAITING APPROVAL plan can be approved"
            )));
        }
        offset += line.len();
    }
    Err(Error::Usage(format!("{origin}: no `Status:` line")))
}

/// The plan at `file` (relative to `root`) as a canonical path, refused
/// unless it is an existing `*.plan.md` inside `<root>/docs/plans/` (a
/// symbolic link must also point inside it).
pub fn resolve(root: &Path, file: &Path) -> Result<PathBuf> {
    let given = root.join(file);
    let name_ok = given
        .file_name()
        .is_some_and(|n| n.to_string_lossy().ends_with(PLAN_SUFFIX));
    if !name_ok {
        return Err(Error::Usage(format!(
            "{}: not a plan file (expected a name ending in {PLAN_SUFFIX})",
            file.display()
        )));
    }
    let path = given
        .canonicalize()
        .map_err(|e| Error::Usage(format!("{}: plan not found: {e}", file.display())))?;
    let dir = root
        .join(PLANS_DIR)
        .canonicalize()
        .map_err(|e| Error::Usage(format!("{PLANS_DIR}/ not found in {}: {e}", root.display())))?;
    if !path.starts_with(&dir) || !path.is_file() {
        return Err(Error::Usage(format!(
            "{}: plans must be files inside {PLANS_DIR}/",
            file.display()
        )));
    }
    Ok(path)
}

/// Approve the plan at `file` (relative to `root`) dated `today`. Writes
/// atomically and only when something changes; never commits.
pub fn approve(root: &Path, file: &Path, today: &str) -> Result<Approval> {
    let path = resolve(root, file)?;
    let origin = file.display().to_string();
    let text = fs::read_to_string(&path)
        .map_err(|e| Error::Usage(format!("{origin}: cannot read plan: {e}")))?;
    let (updated, outcome) = approve_text(&text, &origin, today)?;
    if let Approval::Approved(_) = outcome {
        fsutil::write_atomic(&path, updated.as_bytes())?;
    }
    Ok(outcome)
}

/// Today's local date, `YYYY-MM-DD`, from `date`; UTC when that fails.
pub fn local_today() -> String {
    let out = Command::new("date").arg("+%Y-%m-%d").output();
    if let Ok(o) = out {
        let s = String::from_utf8_lossy(&o.stdout).trim().to_owned();
        if o.status.success() && s.len() == 10 {
            return s;
        }
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    crate::usage::format_timestamp(now)[..10].to_owned()
}

/// `firespecs plan approve <file>`.
pub fn run_approve(root: &Path, file: &Path) -> Result<()> {
    match approve(root, file, &local_today())? {
        Approval::Approved(line) => {
            println!("approved {} → {line}", file.display());
            println!("         not committed; commit it following AGENTS.md");
        }
        Approval::AlreadyApproved(status) => {
            println!(
                "{} is already approved ({status}); nothing changed",
                file.display()
            );
        }
    }
    Ok(())
}
