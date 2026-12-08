//! `firespecs doctor` against temporary repositories and simulated
//! executables. No test touches the network or an AI provider.
#![cfg(unix)]

mod common;

use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use common::TempDir;

/// Planted in the environment to prove doctor never prints it.
const FAKE_SECRET: &str = "sk-test-FIRESPECS-DO-NOT-PRINT-0123456789";

/// Isolated sandbox: a repo directory, a bin directory used as the only PATH
/// entry, and a marker file the fake test runner would create if executed.
struct Sandbox {
    tmp: TempDir,
}

impl Sandbox {
    /// Repo with a committed `firespecs.toml` whose test command is the fake
    /// runner, plus `git` linked into the private bin directory.
    fn valid() -> Self {
        Self::with_test_command("fake-tests --all", true)
    }

    fn with_test_command(command: &str, required: bool) -> Self {
        let sb = Self::bare();
        sb.link_git();
        sb.install_fake_runner();
        sb.git(&["init", "-q", "-b", "main"]);
        sb.write_config(command, required);
        sb.git(&["add", "."]);
        sb.git(&["commit", "-q", "-m", "init"]);
        sb
    }

    /// Directories only: no repo, nothing in bin.
    fn bare() -> Self {
        let tmp = TempDir::new();
        fs::create_dir_all(tmp.path().join("repo")).unwrap();
        fs::create_dir_all(tmp.path().join("bin")).unwrap();
        fs::create_dir_all(tmp.path().join("home")).unwrap();
        Self { tmp }
    }

    fn repo(&self) -> PathBuf {
        self.tmp.path().join("repo")
    }

    fn bin(&self) -> PathBuf {
        self.tmp.path().join("bin")
    }

    fn marker(&self) -> PathBuf {
        self.tmp.path().join("tests-were-run")
    }

    fn write_config(&self, command: &str, required: bool) {
        fs::write(
            self.repo().join("firespecs.toml"),
            format!(
                "[project]\nname = \"sandbox\"\n\n[engine]\nkind = \"mock\"\n\n\
                 [tests]\ncommand = \"{command}\"\nrequired = {required}\n\n\
                 [git]\nauto_commit = false\n"
            ),
        )
        .unwrap();
    }

    fn link_git(&self) {
        symlink(real_git(), self.bin().join("git")).unwrap();
    }

    /// Simulated test runner: records that it ran, which doctor must not do.
    fn install_fake_runner(&self) {
        let path = self.bin().join("fake-tests");
        fs::write(
            &path,
            format!("#!/bin/sh\ntouch '{}'\n", self.marker().display()),
        )
        .unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn env(&self, cmd: &mut Command) {
        cmd.env_clear()
            .env("PATH", self.bin())
            .env("HOME", self.tmp.path().join("home"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
            .env("ANTHROPIC_API_KEY", FAKE_SECRET)
            .env("OPENAI_API_KEY", FAKE_SECRET);
    }

    fn git_in(&self, dir: &Path, args: &[&str]) {
        let mut cmd = Command::new(real_git());
        self.env(&mut cmd);
        let out = cmd.args(args).current_dir(dir).output().unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
    }

    fn git(&self, args: &[&str]) {
        self.git_in(&self.repo(), args);
    }

    fn doctor_in(&self, dir: &Path) -> Run {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_firespecs"));
        self.env(&mut cmd);
        let out = cmd.arg("doctor").current_dir(dir).output().unwrap();
        let run = Run(out);
        assert!(
            !run.all().contains(FAKE_SECRET),
            "secret leaked: {}",
            run.all()
        );
        assert!(!self.marker().exists(), "doctor ran the test suite");
        run
    }

    fn doctor(&self) -> Run {
        self.doctor_in(&self.repo())
    }
}

struct Run(Output);

impl Run {
    fn code(&self) -> Option<i32> {
        self.0.status.code()
    }

    fn stdout(&self) -> String {
        String::from_utf8_lossy(&self.0.stdout).into_owned()
    }

    fn all(&self) -> String {
        format!(
            "{}{}",
            self.stdout(),
            String::from_utf8_lossy(&self.0.stderr)
        )
    }

    /// The report line for `name`, e.g. "[ok  ] git: git version ...".
    fn line(&self, name: &str) -> String {
        let key = format!("] {name}: ");
        self.stdout()
            .lines()
            .find(|l| l.contains(&key))
            .unwrap_or_else(|| panic!("no `{name}` line in:\n{}", self.stdout()))
            .to_owned()
    }

    fn assert_status(&self, name: &str, status: &str) {
        let line = self.line(name);
        assert!(line.starts_with(&format!("[{status:<4}]")), "{line}");
    }
}

fn real_git() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH not set");
    std::env::split_paths(&path)
        .map(|d| d.join("git"))
        .find(|p| p.is_file())
        .expect("these tests need git installed")
}

const ALL_CHECKS: [&str; 6] = [
    "working directory",
    "git",
    "worktree",
    "engine",
    "credentials",
    "test command",
];

#[test]
fn valid_environment_passes_every_check() {
    let sb = Sandbox::valid();
    let run = sb.doctor();
    assert_eq!(run.code(), Some(0), "{}", run.all());
    for name in ALL_CHECKS {
        run.assert_status(name, "ok");
    }
    assert!(run.line("git").contains("git version"));
    assert!(run.line("worktree").contains("clean (main checkout)"));
    assert!(run.line("engine").contains("mock"));
    assert!(run.line("credentials").contains("not required"));
    assert!(run.line("test command").contains("not run"));
}

#[test]
fn missing_git_blocks_with_fix() {
    let sb = Sandbox::valid();
    fs::remove_file(sb.bin().join("git")).unwrap();
    let run = sb.doctor();
    assert_eq!(run.code(), Some(3), "{}", run.all());
    run.assert_status("git", "FAIL");
    assert!(run.stdout().contains("fix: install Git"));
    run.assert_status("worktree", "skip");
    run.assert_status("engine", "ok");
}

#[test]
fn missing_required_test_command_blocks() {
    let sb = Sandbox::with_test_command("no-such-runner --ci", true);
    let run = sb.doctor();
    assert_eq!(run.code(), Some(3), "{}", run.all());
    run.assert_status("test command", "FAIL");
    assert!(run.line("test command").contains("no-such-runner"));
    assert!(run.stdout().contains("change tests.command"));
}

#[test]
fn missing_optional_test_command_only_warns() {
    let sb = Sandbox::with_test_command("no-such-runner", false);
    let run = sb.doctor();
    assert_eq!(run.code(), Some(0), "{}", run.all());
    run.assert_status("test command", "warn");
}

#[test]
fn dirty_main_checkout_blocks() {
    let sb = Sandbox::valid();
    fs::write(sb.repo().join("scratch.txt"), "wip").unwrap();
    let run = sb.doctor();
    assert_eq!(run.code(), Some(3), "{}", run.all());
    run.assert_status("worktree", "FAIL");
    assert!(run.line("worktree").contains("1 uncommitted change(s)"));
    assert!(run.stdout().contains("git worktree add"));
}

#[test]
fn dirty_linked_worktree_counts_as_isolated() {
    let sb = Sandbox::valid();
    let wt = sb.tmp.path().join("wt");
    sb.git(&["worktree", "add", "-q", wt.to_str().unwrap()]);
    fs::write(wt.join("scratch.txt"), "wip").unwrap();
    let run = sb.doctor_in(&wt);
    assert_eq!(run.code(), Some(0), "{}", run.all());
    run.assert_status("worktree", "ok");
    assert!(run
        .line("worktree")
        .contains("isolated in a linked worktree"));
}

#[test]
fn not_a_repository_blocks() {
    let sb = Sandbox::bare();
    sb.link_git();
    sb.install_fake_runner();
    sb.write_config("fake-tests", true);
    let run = sb.doctor();
    assert_eq!(run.code(), Some(3), "{}", run.all());
    run.assert_status("worktree", "FAIL");
    assert!(run.stdout().contains("git init"));
}

#[test]
fn missing_config_blocks_and_suggests_init() {
    let sb = Sandbox::valid();
    sb.git(&["rm", "-q", "firespecs.toml"]);
    sb.git(&["commit", "-q", "-m", "drop config"]);
    let run = sb.doctor();
    assert_eq!(run.code(), Some(3), "{}", run.all());
    run.assert_status("working directory", "FAIL");
    assert!(run.stdout().contains("firespecs init"));
    for name in ["engine", "credentials", "test command"] {
        run.assert_status(name, "skip");
    }
}

#[test]
fn invalid_config_exits_2() {
    let sb = Sandbox::valid();
    fs::write(sb.repo().join("firespecs.toml"), "[git]\nauto_commit = 1\n").unwrap();
    let run = sb.doctor();
    assert_eq!(run.code(), Some(2), "{}", run.all());
    run.assert_status("working directory", "FAIL");
    assert!(run.all().contains("auto_commit"));
}
