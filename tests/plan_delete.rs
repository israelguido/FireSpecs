//! `firespecs plan delete` against temporary git repositories.

mod common;

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

use common::TempDir;

const PLAN: &str = "# Plan: demo

Status: APPROVED 2026-12-01 (nenhum ticket iniciado)
Slug: `demo-plan`

## Tickets

| # | What it delivers | Satisfies | Blocked by | Owner | Status |
| --- | --- | --- | --- | --- | --- |
| T1 | One | AC-T1.1 | — | agent | TO-DO |
";

const FILE: &str = "docs/plans/demo.plan.md";

struct Repo {
    tmp: TempDir,
}

impl Repo {
    /// A repository with the plan committed, plus files that do and don't cite it.
    fn new() -> Self {
        let r = Self {
            tmp: TempDir::new(),
        };
        fs::create_dir_all(r.root().join("docs/plans")).unwrap();
        fs::create_dir_all(r.root().join("docs/wiki")).unwrap();
        fs::write(r.root().join(FILE), PLAN).unwrap();
        fs::write(
            r.root().join("docs/wiki/Notes.md"),
            "See `demo-plan` for details.\n",
        )
        .unwrap();
        fs::write(
            r.root().join("docs/plans/other.plan.md"),
            "Blocked by demo.plan.md\n",
        )
        .unwrap();
        fs::write(r.root().join("README.md"), "Nothing about it.\n").unwrap();
        r.git(&["init", "-q"]);
        r.git(&["add", "."]);
        r.git(&["commit", "-q", "-m", "init"]);
        r
    }
    fn root(&self) -> PathBuf {
        self.tmp.path().to_path_buf()
    }
    fn cmd(&self, program: &str) -> Command {
        let mut c = Command::new(program);
        c.current_dir(self.root())
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_AUTHOR_NAME", "T")
            .env("GIT_AUTHOR_EMAIL", "t@example.invalid")
            .env("GIT_COMMITTER_NAME", "T")
            .env("GIT_COMMITTER_EMAIL", "t@example.invalid");
        c
    }
    fn git(&self, args: &[&str]) -> String {
        let out = self.cmd("git").args(args).output().unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
        String::from_utf8_lossy(&out.stdout).into_owned()
    }
    fn delete(&self, args: &[&str]) -> Output {
        self.cmd(env!("CARGO_BIN_EXE_firespecs"))
            .args(["plan", "delete"])
            .args(args)
            .output()
            .unwrap()
    }
    fn exists(&self, rel: &str) -> bool {
        self.root().join(rel).exists()
    }
}

fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

#[test]
fn deletes_a_committed_plan_and_says_how_to_restore_it() {
    let r = Repo::new();
    let head = r.git(&["rev-parse", "--short", "HEAD"]).trim().to_owned();
    let o = r.delete(&[FILE]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    assert!(!r.exists(FILE));
    let out = text(&o);
    assert!(
        out.contains(&format!(
            "restore with: git restore --source {head} -- {FILE}"
        )),
        "{out}"
    );
    assert!(out.contains("not committed"), "{out}");
    assert!(out.contains("origin/HEAD"), "{out}");
    // Nothing was committed: the deletion is only in the working tree.
    assert_eq!(
        r.git(&["status", "--porcelain"]).trim(),
        format!("D {FILE}")
    );
    r.git(&["restore", "--source", &head, "--", FILE]);
    assert_eq!(fs::read_to_string(r.root().join(FILE)).unwrap(), PLAN);
}

#[test]
fn lists_the_files_that_mention_the_plan() {
    let r = Repo::new();
    let o = r.delete(&[FILE]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    let out = text(&o);
    let listed: Vec<&str> = out
        .split("left as they are):\n")
        .nth(1)
        .unwrap_or("")
        .lines()
        .take_while(|l| l.starts_with("  "))
        .map(str::trim)
        .collect();
    assert_eq!(
        listed,
        ["docs/plans/other.plan.md", "docs/wiki/Notes.md"],
        "{out}"
    );
}

#[test]
fn paths_outside_docs_plans_and_symlinks_exit_2_and_delete_nothing() {
    let r = Repo::new();
    for f in [
        "README.md",
        "docs/wiki/Notes.md",
        "docs/plans/../wiki/Notes.md",
        "docs/plans/nope.plan.md",
    ] {
        let o = r.delete(&[f]);
        assert_eq!(o.status.code(), Some(2), "{f}: {}", text(&o));
    }
    fs::write(r.root().join("outside.plan.md"), PLAN).unwrap();
    std::os::unix::fs::symlink(
        r.root().join("outside.plan.md"),
        r.root().join("docs/plans/out.plan.md"),
    )
    .unwrap();
    std::os::unix::fs::symlink(r.root().join(FILE), r.root().join("docs/plans/in.plan.md"))
        .unwrap();
    for f in ["docs/plans/out.plan.md", "docs/plans/in.plan.md"] {
        let o = r.delete(&[f, "--force"]);
        assert_eq!(o.status.code(), Some(2), "{f}: {}", text(&o));
    }
    assert!(
        r.exists("outside.plan.md")
            && r.exists(FILE)
            && r.exists("README.md")
            && r.exists("docs/wiki/Notes.md")
    );
}

#[test]
fn refuses_what_git_could_not_bring_back() {
    let r = Repo::new();
    fs::write(r.root().join("docs/plans/new.plan.md"), PLAN).unwrap();
    let o = r.delete(&["docs/plans/new.plan.md"]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o));
    assert!(text(&o).contains("never committed"), "{}", text(&o));
    assert!(text(&o).contains("--force"), "{}", text(&o));
    assert!(r.exists("docs/plans/new.plan.md"));

    fs::write(r.root().join(FILE), format!("{PLAN}\nedited\n")).unwrap();
    let o = r.delete(&[FILE]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o));
    assert!(text(&o).contains("uncommitted changes"), "{}", text(&o));
    assert!(r.exists(FILE));
}

#[test]
fn refuses_a_plan_with_a_ticket_in_progress() {
    let r = Repo::new();
    fs::write(
        r.root().join(FILE),
        PLAN.replace("| agent | TO-DO |", "| agent | IN PROGRESS |"),
    )
    .unwrap();
    r.git(&["commit", "-qam", "start T1"]);
    let o = r.delete(&[FILE]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o));
    assert!(
        text(&o).contains("ticket T1 is IN PROGRESS"),
        "{}",
        text(&o)
    );
    assert!(r.exists(FILE));
}

#[test]
fn force_overrides_the_refusals() {
    let r = Repo::new();
    fs::write(
        r.root().join("docs/plans/new.plan.md"),
        PLAN.replace("TO-DO", "IN PROGRESS"),
    )
    .unwrap();
    let o = r.delete(&["docs/plans/new.plan.md", "--force"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    assert!(text(&o).contains("cannot be undone"), "{}", text(&o));
    assert!(!r.exists("docs/plans/new.plan.md"));

    fs::write(r.root().join(FILE), format!("{PLAN}\nedited\n")).unwrap();
    let o = r.delete(&["--force", FILE]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    assert!(!r.exists(FILE));
}

#[test]
fn outside_a_git_repository_it_refuses_without_force() {
    let tmp = TempDir::new();
    fs::create_dir_all(tmp.path().join("docs/plans")).unwrap();
    fs::write(tmp.path().join(FILE), PLAN).unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_firespecs"))
            .args(["plan", "delete"])
            .args(args)
            .current_dir(tmp.path())
            .env("GIT_CEILING_DIRECTORIES", tmp.path().parent().unwrap())
            .output()
            .unwrap()
    };
    let o = run(&[FILE]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o));
    assert!(text(&o).contains("not in a git repository"), "{}", text(&o));
    assert!(tmp.path().join(FILE).exists());
    assert_eq!(run(&[FILE, "--force"]).status.code(), Some(0));
    assert!(!tmp.path().join(FILE).exists());
}
