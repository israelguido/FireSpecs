//! `firespecs plan approve` against temporary plans.

mod common;

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

use common::TempDir;
use firespecs::plan::{approve_text, Approval};

const AWAITING: &str = "# Plan: demo\n\nStatus: AWAITING APPROVAL 2026-12-01\nSlug: `demo`\n\n## Tickets\n\n| # | What it delivers | Satisfies | Blocked by | Owner | Status |\n| --- | --- | --- | --- | --- | --- |\n| T1 | One | AC-T1.1 | — | agent | TO-DO |\n\nStatus: AWAITING APPROVAL is quoted here and must not change.\n";

struct Repo {
    tmp: TempDir,
}

impl Repo {
    fn new() -> Self {
        let r = Self {
            tmp: TempDir::new(),
        };
        fs::create_dir_all(r.root().join("docs/plans")).unwrap();
        r
    }
    fn root(&self) -> PathBuf {
        self.tmp.path().to_path_buf()
    }
    fn write(&self, rel: &str, text: &str) -> PathBuf {
        let path = self.root().join(rel);
        fs::write(&path, text).unwrap();
        path
    }
    fn approve(&self, file: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_firespecs"))
            .args(["plan", "approve", file])
            .current_dir(self.root())
            .output()
            .unwrap()
    }
    fn files(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.root().join("docs/plans"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn today() -> String {
    let out = Command::new("date").arg("+%Y-%m-%d").output().unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

#[test]
fn approves_only_the_status_line() {
    let r = Repo::new();
    let path = r.write("docs/plans/demo.plan.md", AWAITING);
    let out = r.approve("docs/plans/demo.plan.md");
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert!(text(&out).contains("not committed"), "{}", text(&out));
    let expected = AWAITING.replacen(
        "Status: AWAITING APPROVAL 2026-12-01\n",
        &format!("Status: APPROVED {} (nenhum ticket iniciado)\n", today()),
        1,
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), expected);
    // Atomic write leaves no temporary file behind.
    assert_eq!(r.files(), vec!["demo.plan.md"]);
}

#[test]
fn crlf_endings_are_kept() {
    let r = Repo::new();
    let crlf = AWAITING.replace('\n', "\r\n");
    let path = r.write("docs/plans/demo.plan.md", &crlf);
    let out = r.approve("docs/plans/demo.plan.md");
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let expected = crlf.replacen(
        "Status: AWAITING APPROVAL 2026-12-01\r\n",
        &format!("Status: APPROVED {} (nenhum ticket iniciado)\r\n", today()),
        1,
    );
    assert_eq!(fs::read(&path).unwrap(), expected.into_bytes());
}

#[test]
fn already_approved_exits_0_and_changes_nothing() {
    let r = Repo::new();
    let approved = AWAITING.replace(
        "Status: AWAITING APPROVAL 2026-12-01",
        "Status: APPROVED 2026-12-02 (T1 iniciado)",
    );
    let path = r.write("docs/plans/demo.plan.md", &approved);
    let before = fs::metadata(&path).unwrap().modified().unwrap();
    let out = r.approve("docs/plans/demo.plan.md");
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert!(text(&out).contains("already approved"), "{}", text(&out));
    assert_eq!(fs::read_to_string(&path).unwrap(), approved);
    assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), before);
}

#[test]
fn other_statuses_or_no_status_exit_2_unchanged() {
    let r = Repo::new();
    for (status, needle) in [
        ("Status: COMPLETE 2026-12-02", "COMPLETE"),
        ("Status: ARCHIVED 2026-12-02", "ARCHIVED"),
        ("Slug: no status here", "no `Status:` line"),
    ] {
        let plan = AWAITING
            .replace("Status: AWAITING APPROVAL 2026-12-01", status)
            .replace("Status: AWAITING APPROVAL is quoted", "Quoted");
        let path = r.write("docs/plans/demo.plan.md", &plan);
        let out = r.approve("docs/plans/demo.plan.md");
        assert_eq!(out.status.code(), Some(2), "{status}: {}", text(&out));
        assert!(text(&out).contains(needle), "{status}: {}", text(&out));
        assert_eq!(fs::read_to_string(&path).unwrap(), plan);
    }
}

#[test]
fn missing_file_exits_2() {
    let r = Repo::new();
    let out = r.approve("docs/plans/nope.plan.md");
    assert_eq!(out.status.code(), Some(2), "{}", text(&out));
    assert!(text(&out).contains("plan not found"), "{}", text(&out));
}

#[test]
fn files_outside_docs_plans_or_without_the_suffix_exit_2() {
    let r = Repo::new();
    let outside = r.write("demo.plan.md", AWAITING);
    let wrong = r.write("docs/plans/demo.md", AWAITING);
    fs::create_dir_all(r.root().join("docs/other")).unwrap();
    let sibling = r.write("docs/other/x.plan.md", AWAITING);
    for file in [
        "demo.plan.md",
        "docs/plans/demo.md",
        "docs/plans/../other/x.plan.md",
    ] {
        let out = r.approve(file);
        assert_eq!(out.status.code(), Some(2), "{file}: {}", text(&out));
    }
    for path in [&outside, &wrong, &sibling] {
        assert_eq!(fs::read_to_string(path).unwrap(), AWAITING);
    }
}

#[cfg(unix)]
#[test]
fn symlink_pointing_outside_docs_plans_exits_2() {
    let r = Repo::new();
    let target = r.write("elsewhere.plan.md", AWAITING);
    std::os::unix::fs::symlink(&target, r.root().join("docs/plans/link.plan.md")).unwrap();
    let out = r.approve("docs/plans/link.plan.md");
    assert_eq!(out.status.code(), Some(2), "{}", text(&out));
    assert_eq!(fs::read_to_string(&target).unwrap(), AWAITING);
}

#[test]
fn approve_text_uses_the_given_date_and_only_the_first_status_line() {
    let (out, outcome) = approve_text(AWAITING, "demo", "2030-01-02").unwrap();
    assert_eq!(
        outcome,
        Approval::Approved("Status: APPROVED 2030-01-02 (nenhum ticket iniciado)".into())
    );
    assert!(out.contains("\nStatus: AWAITING APPROVAL is quoted here"));
    assert_eq!(out.lines().count(), AWAITING.lines().count());
    // Text after the date on the status line is replaced too.
    let noted = AWAITING.replace("APPROVAL 2026-12-01", "APPROVAL 2026-12-01 (revisado)");
    let (out, _) = approve_text(&noted, "demo", "2030-01-02").unwrap();
    assert!(!out.contains("revisado"));
}
