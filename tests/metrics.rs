//! End-to-end tests of `firespecs metrics` with a temporary Git repository,
//! synthetic Claude Code logs and test prices. No real logs are read:
//! `CLAUDE_CONFIG_DIR` and `HOME` point inside the temporary directory.

mod common;

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

use common::TempDir;
use firespecs::metrics::{self, Env};
use firespecs::plan_metrics::{self, Commit, Cost, Elapsed, MetricsRow, Tokens};
use firespecs::usage::parse_timestamp;
use firespecs::MetricsCommand;

const PLAN: &str = "docs/plans/demo.plan.md";

const PLAN_TEXT: &str = "# Plan: demo

Status: APPROVED 2026-12-08 (T1 completo, T2 iniciado)

## Tickets

| # | What it delivers | Satisfies | Blocked by | Owner | Status |
| --- | --- | --- | --- | --- | --- |
| T1 | First | AC-T1.1 | — | agent | COMPLETE (ok) |
| T2 | Second | AC-T2.1 | T1 | agent | IN PROGRESS |
| T3 | Third | AC-T3.1 | T2 | agent | TO-DO |

## T1 · First
";

/// Test prices: $1 per million input tokens, $2 per million output tokens.
const CONFIG: &str = r#"
[pricing."test-model"]
input = 1
output = 2
cache_write_5m = 0
cache_write_1h = 0
cache_read = 0
"#;

struct Repo {
    tmp: TempDir,
    head: String,
}

impl Repo {
    fn new() -> Self {
        let tmp = TempDir::new();
        let mut repo = Self {
            tmp,
            head: String::new(),
        };
        let root = repo.root();
        fs::create_dir_all(root.join("docs/plans")).unwrap();
        fs::create_dir_all(repo.claude().join("projects/p")).unwrap();
        fs::create_dir_all(repo.tmp.path().join("home")).unwrap();
        fs::write(root.join(PLAN), PLAN_TEXT).unwrap();
        fs::write(root.join("firespecs.toml"), CONFIG).unwrap();
        repo.git(&["init", "-q", "-b", "main"]);
        repo.git(&["add", "."]);
        repo.git(&["commit", "-q", "-m", "init"]);
        repo.head = repo.git(&["rev-parse", "HEAD"]).trim().to_owned();
        repo
    }

    fn root(&self) -> PathBuf {
        let root = self.tmp.path().join("repo");
        fs::create_dir_all(&root).unwrap();
        root.canonicalize().unwrap()
    }

    fn claude(&self) -> PathBuf {
        self.tmp.path().join("claude")
    }

    fn env_vars(&self, cmd: &mut Command) {
        cmd.env("CLAUDE_CONFIG_DIR", self.claude())
            .env("HOME", self.tmp.path().join("home"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_AUTHOR_NAME", "T")
            .env("GIT_AUTHOR_EMAIL", "t@example.invalid")
            .env("GIT_COMMITTER_NAME", "T")
            .env("GIT_COMMITTER_EMAIL", "t@example.invalid");
    }

    fn git(&self, args: &[&str]) -> String {
        let mut cmd = Command::new("git");
        self.env_vars(&mut cmd);
        let out = cmd.args(args).current_dir(self.root()).output().unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    fn run(&self, args: &[&str]) -> Output {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_firespecs"));
        self.env_vars(&mut cmd);
        cmd.arg("metrics")
            .args(args)
            .current_dir(self.root())
            .output()
            .unwrap()
    }

    fn env_at(&self, now: &str) -> Env {
        Env {
            now_ms: parse_timestamp(now).unwrap(),
            claude_config_dir: Some(self.claude().into_os_string()),
            home: Some(self.tmp.path().join("home")),
        }
    }

    /// One assistant log line per message, shaped like Claude Code's.
    fn log(&self, entries: &[(&str, &str, &str, u64, u64)]) {
        let lines: Vec<String> = entries
            .iter()
            .map(|(id, model, ts, input, output)| {
                format!(
                    r#"{{"type":"assistant","timestamp":"{ts}","cwd":"{cwd}","message":{{"id":"{id}","model":"{model}","usage":{{"input_tokens":{input},"output_tokens":{output}}}}}}}"#,
                    cwd = self.root().display()
                )
            })
            .collect();
        fs::write(
            self.claude().join("projects/p/session.jsonl"),
            lines.join("\n") + "\n",
        )
        .unwrap();
    }

    fn plan_rows(&self) -> Vec<MetricsRow> {
        plan_metrics::read_file(&self.root().join(PLAN))
            .unwrap()
            .unwrap_or_default()
    }

    fn short_head(&self) -> String {
        self.head[..7].to_owned()
    }
}

fn code(out: &Output) -> Option<i32> {
    out.status.code()
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn start_cmd(ticket: &str) -> MetricsCommand {
    MetricsCommand::Start {
        ticket: ticket.to_owned(),
        plan: None,
    }
}

fn stop_cmd(ticket: &str) -> MetricsCommand {
    MetricsCommand::Stop {
        ticket: ticket.to_owned(),
        plan: None,
        commit: None,
    }
}

#[test]
fn start_then_stop_writes_the_row_with_time_tokens_cost_and_commit() {
    let r = Repo::new();
    r.log(&[
        ("m0", "test-model", "2026-12-08T09:59:59Z", 999, 999), // before start
        ("m1", "test-model", "2026-12-08T10:10:00Z", 1_000_000, 0),
        ("m1", "test-model", "2026-12-08T10:10:00Z", 1_000_000, 0), // duplicate
        ("m2", "test-model", "2026-12-08T11:00:00Z", 0, 500_000),
        ("m3", "test-model", "2026-12-08T11:02:04Z", 999, 999), // after stop
    ]);
    let root = r.root();
    metrics::run(start_cmd("T2"), &root, &r.env_at("2026-12-08T10:00:00Z")).unwrap();

    let state = fs::read_to_string(root.join(".firespecs/metrics.json")).unwrap();
    assert!(
        state.contains("\"T2\"") && state.contains("2026-12-08T10:00:00Z"),
        "{state}"
    );
    assert_eq!(
        fs::read_to_string(root.join(".firespecs/.gitignore")).unwrap(),
        "*\n"
    );
    assert_eq!(
        r.git(&["status", "--porcelain"]),
        "",
        "state must be ignored by git"
    );

    metrics::run(stop_cmd("T2"), &root, &r.env_at("2026-12-08T11:02:03Z")).unwrap();
    let rows = r.plan_rows();
    assert_eq!(
        rows,
        vec![MetricsRow {
            ticket: "T2".into(),
            elapsed: Elapsed(3723),
            tokens: Tokens(1_500_000),
            cost: Cost::Cents(200), // $1 input + $1 output
            commit: Commit::new(&r.head).unwrap(),
        }]
    );
    let plan = fs::read_to_string(root.join(PLAN)).unwrap();
    assert!(
        plan.contains(&format!(
            "| T2 | 1h 02m 03s | 1.500.000 | ~$2.00 | {} |",
            r.short_head()
        )),
        "{plan}"
    );
    // The window is closed: a second stop has nothing to close.
    let state = fs::read_to_string(root.join(".firespecs/metrics.json")).unwrap();
    assert!(!state.contains("\"T2\""), "{state}");
}

#[test]
fn binary_start_and_stop_use_the_system_clock() {
    let r = Repo::new();
    let out = r.run(&["start", "T2"]);
    assert_eq!(code(&out), Some(0), "{}", text(&out));
    assert!(text(&out).contains("started  T2"), "{}", text(&out));
    let out = r.run(&["stop", "T2"]);
    assert_eq!(code(&out), Some(0), "{}", text(&out));
    assert!(text(&out).contains("(estimate)"), "{}", text(&out));
    let rows = r.plan_rows();
    assert_eq!(rows.len(), 1);
    assert!(rows[0].elapsed.secs() < 60, "{:?}", rows[0]);
    assert!(
        rows[0].elapsed.to_string().starts_with("0h 00m "),
        "{:?}",
        rows[0]
    );
    assert_eq!(rows[0].tokens, Tokens(0));
    assert_eq!(rows[0].cost, Cost::Cents(0));
}

#[test]
fn starting_twice_keeps_the_first_start() {
    let r = Repo::new();
    let root = r.root();
    metrics::run(start_cmd("T2"), &root, &r.env_at("2026-12-08T10:00:00Z")).unwrap();
    metrics::run(start_cmd("T2"), &root, &r.env_at("2026-12-08T10:30:00Z")).unwrap();
    metrics::run(stop_cmd("T2"), &root, &r.env_at("2026-12-08T11:00:00Z")).unwrap();
    assert_eq!(r.plan_rows()[0].elapsed, Elapsed(3600));
}

#[test]
fn stop_without_start_exits_3_and_suggests_record() {
    let r = Repo::new();
    let out = r.run(&["stop", "T2"]);
    assert_eq!(code(&out), Some(3), "{}", text(&out));
    assert!(
        text(&out).contains("firespecs metrics record T2"),
        "{}",
        text(&out)
    );
    assert!(r.plan_rows().is_empty());
}

#[test]
fn record_writes_a_past_window_with_the_given_commit() {
    let r = Repo::new();
    r.log(&[
        ("m1", "test-model", "2026-12-08T18:04:00Z", 2_000_000, 0),
        ("m2", "test-model", "2026-12-08T18:06:00Z", 7, 7), // outside
    ]);
    let out = r.run(&[
        "record",
        "T1",
        "--from",
        "2026-12-08T18:03:09Z",
        "--to",
        "2026-12-08T18:05:18Z",
        "--commit",
        "183c0b4815d330267b0f0c0059a97a8e0e4c8649",
        "--plan",
        PLAN,
    ]);
    assert_eq!(code(&out), Some(0), "{}", text(&out));
    assert_eq!(
        r.plan_rows(),
        vec![MetricsRow {
            ticket: "T1".into(),
            elapsed: Elapsed(129),
            tokens: Tokens(2_000_000),
            cost: Cost::Cents(200),
            commit: Commit::new("183c0b4").unwrap(),
        }]
    );
}

#[test]
fn record_defaults_to_head_and_rejects_bad_windows() {
    let r = Repo::new();
    let out = r.run(&[
        "record",
        "T1",
        "--from",
        "2026-12-08T18:00:00Z",
        "--to",
        "2026-12-08T18:00:10Z",
    ]);
    assert_eq!(code(&out), Some(0), "{}", text(&out));
    assert_eq!(r.plan_rows()[0].commit.as_str(), r.short_head());

    let out = r.run(&[
        "record",
        "T1",
        "--from",
        "yesterday",
        "--to",
        "2026-12-08T18:00:10Z",
    ]);
    assert_eq!(code(&out), Some(2), "{}", text(&out));
    assert!(text(&out).contains("invalid timestamp"), "{}", text(&out));

    let out = r.run(&[
        "record",
        "T1",
        "--from",
        "2026-12-08T18:00:10Z",
        "--to",
        "2026-12-08T18:00:00Z",
    ]);
    assert_eq!(code(&out), Some(2), "{}", text(&out));

    let out = r.run(&[
        "record",
        "T1",
        "--from",
        "2026-12-08T18:00:00Z",
        "--to",
        "2026-12-08T18:00:10Z",
        "--commit",
        "xyz",
    ]);
    assert_eq!(code(&out), Some(2), "{}", text(&out));
}

#[test]
fn model_without_price_gives_unknown_cost_and_a_warning() {
    let r = Repo::new();
    r.log(&[("m1", "mystery-model", "2026-12-08T18:00:05Z", 10, 10)]);
    let out = r.run(&[
        "record",
        "T1",
        "--from",
        "2026-12-08T18:00:00Z",
        "--to",
        "2026-12-08T18:00:10Z",
    ]);
    assert_eq!(code(&out), Some(0), "{}", text(&out));
    assert!(
        text(&out).contains("no price for model `mystery-model`"),
        "{}",
        text(&out)
    );
    assert_eq!(r.plan_rows()[0].cost, Cost::Unknown);
}

#[test]
fn show_prints_rows_and_the_plan_total() {
    let r = Repo::new();
    let out = r.run(&["show"]);
    assert_eq!(code(&out), Some(0), "{}", text(&out));
    assert!(
        text(&out).contains("no ## Métricas section yet"),
        "{}",
        text(&out)
    );

    r.log(&[("m1", "test-model", "2026-12-08T18:00:05Z", 1_000_000, 0)]);
    let rec = |t: &str, from: &str, to: &str| {
        let out = r.run(&["record", t, "--from", from, "--to", to]);
        assert_eq!(code(&out), Some(0), "{}", text(&out));
    };
    rec("T1", "2026-12-08T18:00:00Z", "2026-12-08T18:00:10Z"); // 10 s, 1M, $1
    rec("T2", "2026-12-08T19:00:00Z", "2026-12-08T20:00:50Z"); // 1h 00m 50s, 0, $0
    let out = r.run(&["show"]);
    assert_eq!(code(&out), Some(0), "{}", text(&out));
    let t = text(&out);
    assert!(t.contains(PLAN), "{t}");
    assert!(t.contains("Custo (USD)"), "{t}");
    let total = t.lines().find(|l| l.starts_with("Total")).unwrap();
    assert!(total.contains("1h 01m 00s"), "{total}");
    assert!(total.contains("1.000.000"), "{total}");
    assert!(total.contains("~$1.00"), "{total}");
    assert!(t.contains("estimate"), "{t}");
}

#[test]
fn show_total_is_unknown_when_any_cost_is_unknown() {
    let rows = vec![
        MetricsRow {
            ticket: "T1".into(),
            elapsed: Elapsed(1),
            tokens: Tokens(1),
            cost: Cost::Cents(5),
            commit: Commit::new("abcdef0").unwrap(),
        },
        MetricsRow {
            ticket: "T2".into(),
            elapsed: Elapsed(2),
            tokens: Tokens(2),
            cost: Cost::Unknown,
            commit: Commit::new("abcdef0").unwrap(),
        },
    ];
    let total = metrics::MetricsTotal::of(&rows);
    assert_eq!(total.cost, Cost::Unknown);
    assert_eq!(total.elapsed, Elapsed(3));
    assert_eq!(total.tokens, Tokens(3));
}

#[test]
fn without_plan_option_zero_or_several_candidates_exit_2_with_the_list() {
    let r = Repo::new();
    let root = r.root();
    // Zero: the only APPROVED plan has nothing IN PROGRESS.
    fs::write(
        root.join(PLAN),
        PLAN_TEXT.replace("| IN PROGRESS |", "| TO-DO |"),
    )
    .unwrap();
    let out = r.run(&["show"]);
    assert_eq!(code(&out), Some(2), "{}", text(&out));
    assert!(text(&out).contains("no APPROVED plan"), "{}", text(&out));
    assert!(text(&out).contains(PLAN), "{}", text(&out));

    // Two: both listed with their running tickets.
    fs::write(root.join(PLAN), PLAN_TEXT).unwrap();
    fs::write(root.join("docs/plans/other.plan.md"), PLAN_TEXT).unwrap();
    let out = r.run(&["start", "T2"]);
    assert_eq!(code(&out), Some(2), "{}", text(&out));
    let t = text(&out);
    assert!(t.contains("more than one"), "{t}");
    assert!(
        t.contains("demo.plan.md (T2)") && t.contains("other.plan.md (T2)"),
        "{t}"
    );

    // A plan that is not APPROVED is never a candidate.
    fs::write(
        root.join("docs/plans/other.plan.md"),
        PLAN_TEXT.replace("Status: APPROVED", "Status: AWAITING APPROVAL"),
    )
    .unwrap();
    let out = r.run(&["start", "T2"]);
    assert_eq!(code(&out), Some(0), "{}", text(&out));

    // --plan picks explicitly.
    let out = r.run(&["show", "--plan", "docs/plans/other.plan.md"]);
    assert_eq!(code(&out), Some(0), "{}", text(&out));
    let out = r.run(&["show", "--plan", "docs/plans/missing.plan.md"]);
    assert_eq!(code(&out), Some(2), "{}", text(&out));
}

#[test]
fn bad_or_unknown_tickets_exit_2() {
    let r = Repo::new();
    for ticket in ["T9", "X1", "T", "t2"] {
        let out = r.run(&["start", ticket]);
        assert_eq!(code(&out), Some(2), "{ticket}: {}", text(&out));
    }
    assert!(!r.root().join(".firespecs/metrics.json").exists());
}

#[test]
fn without_head_commit_stop_exits_3_unless_commit_is_given() {
    let r = Repo::new();
    let root = r.root();
    fs::remove_dir_all(root.join(".git")).unwrap();
    let out = r.run(&[
        "record",
        "T1",
        "--from",
        "2026-12-08T18:00:00Z",
        "--to",
        "2026-12-08T18:00:10Z",
    ]);
    assert_eq!(code(&out), Some(3), "{}", text(&out));
    assert!(text(&out).contains("--commit"), "{}", text(&out));
    let out = r.run(&[
        "record",
        "T1",
        "--from",
        "2026-12-08T18:00:00Z",
        "--to",
        "2026-12-08T18:00:10Z",
        "--commit",
        "abcdef0",
    ]);
    assert_eq!(code(&out), Some(0), "{}", text(&out));
}

#[test]
fn invalid_config_exits_2() {
    let r = Repo::new();
    fs::write(
        r.root().join("firespecs.toml"),
        "[pricing.\"m\"]\ninput = 1\n",
    )
    .unwrap();
    let out = r.run(&[
        "record",
        "T1",
        "--from",
        "2026-12-08T18:00:00Z",
        "--to",
        "2026-12-08T18:00:10Z",
    ]);
    assert_eq!(code(&out), Some(2), "{}", text(&out));
    assert!(r.plan_rows().is_empty());
}

#[test]
fn timestamps_format_back_to_rfc3339_utc() {
    use firespecs::usage::format_timestamp;
    for ts in [
        "1970-01-01T00:00:00Z",
        "2024-02-29T23:59:59Z",
        "2026-12-08T18:36:55Z",
        "2100-03-01T00:00:00Z",
    ] {
        assert_eq!(format_timestamp(parse_timestamp(ts).unwrap()), ts);
    }
    // Offsets are normalized to UTC; milliseconds are dropped.
    assert_eq!(
        format_timestamp(parse_timestamp("2026-12-08T15:36:55.900-03:00").unwrap()),
        "2026-12-08T18:36:55Z"
    );
}
