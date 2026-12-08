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

// ---- delete ------------------------------------------------------------------

/// `git <args>` in `root`: stdout on success, `None` on failure or without git.
fn git(root: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// What `delete` found and did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deletion {
    /// Repository files that mention the plan's slug or file name.
    pub references: Vec<String>,
    /// Commit the deleted file can be restored from, when git has it.
    pub restore_from: Option<String>,
    /// Path of the plan relative to the repository, as git spells it.
    pub rel: String,
}

/// Delete the plan at `file` (relative to `root`). Refuses, unless `force`,
/// when git could not bring it back (never committed, uncommitted changes, no
/// repository) or a ticket is `IN PROGRESS`. Never commits.
pub fn delete(root: &Path, file: &Path, force: bool) -> Result<Deletion> {
    let given = root.join(file);
    if fs::symlink_metadata(&given).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(Error::Usage(format!(
            "{}: is a symbolic link; delete the plan file itself",
            file.display()
        )));
    }
    let path = resolve(root, file)?;
    let origin = file.display().to_string();
    let text = fs::read_to_string(&path)
        .map_err(|e| Error::Usage(format!("{origin}: cannot read plan: {e}")))?;
    let top = git(root, &["rev-parse", "--show-toplevel"]).map(|s| PathBuf::from(s.trim()));
    let rel = top
        .as_ref()
        .and_then(|t| t.canonicalize().ok())
        .and_then(|t| path.strip_prefix(t).ok().map(Path::to_path_buf))
        .unwrap_or_else(|| file.to_path_buf())
        .to_string_lossy()
        .replace('\\', "/");

    let mut refusals = Vec::new();
    let tracked =
        top.is_some() && git(root, &["ls-files", "--error-unmatch", "--", &rel]).is_some();
    if top.is_none() {
        refusals.push("it is not in a git repository, so it could not be restored".to_owned());
    } else if !tracked {
        refusals.push("it was never committed, so git could not restore it".to_owned());
    } else if git(root, &["status", "--porcelain", "--", &rel])
        .is_some_and(|s| !s.trim().is_empty())
    {
        refusals.push("it has uncommitted changes, which git could not restore".to_owned());
    }
    if let Ok(tickets) = crate::plan_metrics::tickets(&text, &origin) {
        let busy: Vec<_> = tickets
            .iter()
            .filter(|t| t.in_progress())
            .map(|t| t.id.as_str())
            .collect();
        if !busy.is_empty() {
            refusals.push(format!("ticket {} is IN PROGRESS", busy.join(", ")));
        }
    }
    if !refusals.is_empty() && !force {
        return Err(Error::Usage(format!(
            "{origin}: not deleted: {}. To delete it anyway, run `firespecs plan delete --force {origin}` in a terminal",
            refusals.join("; ")
        )));
    }

    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let slug = crate::plan_metrics::plan_slug(&text)
        .unwrap_or_else(|| name.trim_end_matches(PLAN_SUFFIX).to_owned());
    let mut references: Vec<String> = match top {
        Some(_) => git(
            root,
            &["grep", "-l", "-F", "-e", &slug, "-e", &name, "--", "."],
        )
        .unwrap_or_default()
        .lines()
        .map(|l| l.trim().to_owned())
        .collect(),
        None => Vec::new(),
    };
    // git grep prints paths relative to `root`; compare against the plan's.
    let own = file.to_string_lossy().replace('\\', "/");
    references.retain(|r| !r.is_empty() && *r != own && *r != rel);
    references.sort();
    let restore_from = if tracked {
        git(root, &["log", "-1", "--format=%h", "--", &rel]).map(|s| s.trim().to_owned())
    } else {
        None
    };
    fs::remove_file(&path)?;
    Ok(Deletion {
        references,
        restore_from: restore_from.filter(|s| !s.is_empty()),
        rel,
    })
}

/// `firespecs plan delete [--force] <file>`.
pub fn run_delete(root: &Path, file: &Path, force: bool) -> Result<()> {
    let d = delete(root, file, force)?;
    if !d.references.is_empty() {
        println!("files that mention this plan (left as they are):");
        for r in &d.references {
            println!("  {r}");
        }
    }
    println!("deleted {}", file.display());
    match &d.restore_from {
        Some(c) => println!("  restore with: git restore --source {c} -- {}", d.rel),
        None => println!("  git has no copy of it: this cannot be undone"),
    }
    println!("  not committed; commit it following AGENTS.md");
    println!(
        "  the Plans panel also reads origin/HEAD: the plan stays there until the deletion is pushed"
    );
    Ok(())
}
