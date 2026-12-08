mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::TempDir;
use firespecs::config::Config;
use firespecs::usage::{self, ModelUsage, Window};

const SECRET: &str = "SECRET-PROMPT-TEXT-never-copied";

/// One assistant log line, shaped like Claude Code's.
fn entry(id: &str, model: &str, ts: &str, cwd: &Path, input: u64, output: u64) -> String {
    serde_line(id, model, ts, cwd, input, output, 100, 0, 7)
}

#[allow(clippy::too_many_arguments)]
fn serde_line(
    id: &str,
    model: &str,
    ts: &str,
    cwd: &Path,
    input: u64,
    output: u64,
    w5: u64,
    w1h: u64,
    read: u64,
) -> String {
    format!(
        r#"{{"type":"assistant","timestamp":"{ts}","cwd":"{cwd}","sessionId":"s","message":{{"id":"{id}","model":"{model}","role":"assistant","content":[{{"type":"text","text":"{SECRET}"}}],"usage":{{"input_tokens":{input},"output_tokens":{output},"cache_creation_input_tokens":{c},"cache_read_input_tokens":{read},"cache_creation":{{"ephemeral_5m_input_tokens":{w5},"ephemeral_1h_input_tokens":{w1h}}}}}}}}}"#,
        cwd = cwd.display(),
        c = w5 + w1h,
    )
}

/// A fake Claude config dir with one project folder.
struct Fake {
    tmp: TempDir,
}

impl Fake {
    fn new() -> Self {
        let f = Self {
            tmp: TempDir::new(),
        };
        fs::create_dir_all(f.repo()).unwrap();
        fs::create_dir_all(f.other()).unwrap();
        f
    }
    fn config(&self) -> PathBuf {
        self.tmp.path().join("claude")
    }
    fn repo(&self) -> PathBuf {
        self.tmp.path().join("repo")
    }
    fn other(&self) -> PathBuf {
        self.tmp.path().join("other-project")
    }
    fn write(&self, rel: &str, lines: &[String]) {
        let path = self.config().join("projects").join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, lines.join("\n") + "\n").unwrap();
    }
    fn collect(&self, roots: &[PathBuf], start: &str, end: &str) -> usage::Collected {
        usage::collect(&[self.config()], roots, Window::parse(start, end).unwrap()).unwrap()
    }
}

const START: &str = "2026-12-08T10:00:00Z";
const END: &str = "2026-12-08T11:00:00Z";

#[test]
fn window_bounds_are_inclusive_and_outside_is_ignored() {
    let f = Fake::new();
    let r = f.repo();
    f.write(
        "p/s.jsonl",
        &[
            entry("before", "m", "2026-12-08T09:59:59.999Z", &r, 1, 1),
            entry("at-start", "m", "2026-12-08T10:00:00.000Z", &r, 10, 1),
            entry("middle", "m", "2026-12-08T10:30:00.123Z", &r, 20, 2),
            entry("at-end", "m", "2026-12-08T11:00:00Z", &r, 30, 3),
            entry("after", "m", "2026-12-08T11:00:00.001Z", &r, 1, 1),
        ],
    );
    let got = f.collect(&[r], START, END);
    assert_eq!(got.messages, 3);
    let m = got.by_model["m"];
    assert_eq!((m.input, m.output), (60, 6));
}

#[test]
fn other_project_cwd_is_ignored_and_subfolders_count() {
    let f = Fake::new();
    let sub = f.repo().join("src");
    f.write(
        "p/s.jsonl",
        &[
            entry("mine", "m", "2026-12-08T10:10:00Z", &f.repo(), 5, 0),
            entry("subdir", "m", "2026-12-08T10:11:00Z", &sub, 6, 0),
            entry("theirs", "m", "2026-12-08T10:12:00Z", &f.other(), 1000, 0),
            // Same prefix, different folder: /tmp/x/repo-other is not under /tmp/x/repo.
            entry(
                "prefix",
                "m",
                "2026-12-08T10:13:00Z",
                &f.tmp.path().join("repo-other"),
                1000,
                0,
            ),
        ],
    );
    let got = f.collect(&[f.repo()], START, END);
    assert_eq!(got.messages, 2);
    assert_eq!(got.by_model["m"].input, 11);
}

#[test]
fn duplicated_message_ids_count_once() {
    let f = Fake::new();
    let r = f.repo();
    let line = entry("msg_1", "m", "2026-12-08T10:10:00Z", &r, 10, 5);
    f.write("p/s.jsonl", &[line.clone(), line.clone(), line]);
    let got = f.collect(&[r], START, END);
    assert_eq!(got.messages, 1);
    assert_eq!(got.by_model["m"].output, 5);
}

#[test]
fn models_are_summed_separately_with_every_token_kind() {
    let f = Fake::new();
    let r = f.repo();
    f.write(
        "p/s.jsonl",
        &[
            serde_line(
                "a",
                "claude-opus",
                "2026-12-08T10:01:00Z",
                &r,
                1,
                2,
                3,
                4,
                5,
            ),
            serde_line(
                "b",
                "claude-opus",
                "2026-12-08T10:02:00Z",
                &r,
                10,
                20,
                30,
                40,
                50,
            ),
            serde_line(
                "c",
                "claude-haiku",
                "2026-12-08T10:03:00Z",
                &r,
                7,
                7,
                0,
                0,
                0,
            ),
        ],
    );
    let got = f.collect(&[r], START, END);
    assert_eq!(
        got.by_model["claude-opus"],
        ModelUsage {
            input: 11,
            output: 22,
            cache_write_5m: 33,
            cache_write_1h: 44,
            cache_read: 55
        }
    );
    assert_eq!(got.by_model["claude-haiku"].total(), 14);
    assert_eq!(got.total_tokens(), 165 + 14);
}

#[test]
fn cache_write_without_split_counts_as_5m() {
    let f = Fake::new();
    let r = f.repo();
    let line = format!(
        r#"{{"timestamp":"2026-12-08T10:01:00Z","cwd":"{}","message":{{"id":"x","model":"m","usage":{{"input_tokens":1,"output_tokens":1,"cache_creation_input_tokens":90,"cache_read_input_tokens":0}}}}}}"#,
        r.display()
    );
    f.write("p/s.jsonl", &[line]);
    let got = f.collect(&[r], START, END);
    assert_eq!(got.by_model["m"].cache_write_5m, 90);
    assert_eq!(got.by_model["m"].cache_write_1h, 0);
}

#[test]
fn subagent_logs_are_included() {
    let f = Fake::new();
    let r = f.repo();
    f.write(
        "p/s.jsonl",
        &[entry("main", "m", "2026-12-08T10:01:00Z", &r, 1, 0)],
    );
    f.write(
        "p/s/subagents/agent-1.jsonl",
        &[entry("sub", "m", "2026-12-08T10:02:00Z", &r, 2, 0)],
    );
    let got = f.collect(&[r], START, END);
    assert_eq!(got.messages, 2);
    assert_eq!(got.files, 2);
    assert_eq!(got.by_model["m"].input, 3);
}

#[test]
fn invalid_json_lines_are_skipped_and_counted() {
    let f = Fake::new();
    let r = f.repo();
    f.write(
        "p/s.jsonl",
        &[
            "{not json".to_owned(),
            entry("ok", "m", "2026-12-08T10:01:00Z", &r, 4, 0),
            r#"{"type":"user","message":{"role":"user","content":"hi"}}"#.to_owned(),
            "[1, 2".to_owned(),
        ],
    );
    let got = f.collect(&[r], START, END);
    assert_eq!(got.messages, 1);
    assert_eq!(got.invalid_lines, 2);
}

#[test]
fn nothing_from_message_content_is_kept() {
    let f = Fake::new();
    let r = f.repo();
    f.write(
        "p/s.jsonl",
        &[entry("a", "m", "2026-12-08T10:01:00Z", &r, 1, 1)],
    );
    let got = f.collect(&[r], START, END);
    assert!(!format!("{got:?}").contains(SECRET));
    assert_eq!(got.by_model.keys().collect::<Vec<_>>(), vec!["m"]);
}

#[test]
fn missing_config_dir_collects_nothing() {
    let f = Fake::new();
    let got = usage::collect(
        &[f.tmp.path().join("does-not-exist")],
        &[f.repo()],
        Window::parse(START, END).unwrap(),
    )
    .unwrap();
    assert_eq!(got, usage::Collected::default());
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_AUTHOR_NAME", "T")
        .env("GIT_AUTHOR_EMAIL", "t@example.invalid")
        .env("GIT_COMMITTER_NAME", "T")
        .env("GIT_COMMITTER_EMAIL", "t@example.invalid")
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

#[test]
fn worktrees_of_the_same_repo_count() {
    let f = Fake::new();
    let repo = f.repo();
    git(&repo, &["init", "-q", "-b", "main"]);
    fs::write(repo.join("a.txt"), "a").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-q", "-m", "init"]);
    let wt = f.tmp.path().join("repo-t2");
    git(&repo, &["worktree", "add", "-q", wt.to_str().unwrap()]);

    let roots = usage::repo_roots(&repo);
    let canon: Vec<PathBuf> = roots.iter().map(|p| p.canonicalize().unwrap()).collect();
    assert!(canon.contains(&repo.canonicalize().unwrap()), "{roots:?}");
    assert!(canon.contains(&wt.canonicalize().unwrap()), "{roots:?}");

    f.write(
        "p/s.jsonl",
        &[
            entry("main", "m", "2026-12-08T10:01:00Z", &repo, 1, 0),
            entry("wt", "m", "2026-12-08T10:02:00Z", &wt, 2, 0),
            entry("other", "m", "2026-12-08T10:03:00Z", &f.other(), 100, 0),
        ],
    );
    let got = f.collect(&roots, START, END);
    assert_eq!(got.messages, 2);
    assert_eq!(got.by_model["m"].input, 3);
}

#[test]
fn repo_roots_falls_back_to_root_outside_git() {
    let f = Fake::new();
    assert_eq!(usage::repo_roots(&f.other()), vec![f.other()]);
}

#[test]
fn claude_dirs_from_env_home_and_config() {
    let home = PathBuf::from("/home/u");
    let mut config = Config::default();
    assert_eq!(
        usage::claude_dirs(&config, None, Some(home.clone())),
        vec![home.join(".claude")]
    );
    assert_eq!(
        usage::claude_dirs(&config, Some("/custom".into()), Some(home.clone())),
        vec![PathBuf::from("/custom")]
    );
    config.metrics.claude_dirs = vec![
        "~/.claude-pessoal".into(),
        "/abs/dir".into(),
        "~/.claude".into(),
    ];
    assert_eq!(
        usage::claude_dirs(&config, None, Some(home.clone())),
        vec![
            home.join(".claude"),
            home.join(".claude-pessoal"),
            PathBuf::from("/abs/dir")
        ]
    );
}

#[test]
fn metrics_section_parses_in_firespecs_toml() {
    let c = Config::parse("[metrics]\nclaude_dirs = [\"~/.claude-pessoal\"]\n", "t").unwrap();
    assert_eq!(c.metrics.claude_dirs, vec!["~/.claude-pessoal"]);
    assert!(Config::parse("[metrics]\nclaude_dir = \"x\"\n", "t").is_err());
}

#[test]
fn timestamps_parse_to_epoch_millis() {
    assert_eq!(usage::parse_timestamp("1970-01-01T00:00:00Z").unwrap(), 0);
    assert_eq!(
        usage::parse_timestamp("2000-03-01T00:00:00Z").unwrap(),
        951_868_800_000
    );
    assert_eq!(
        usage::parse_timestamp("2026-12-08T15:38:34.331Z").unwrap(),
        1_796_744_314_331
    );
    assert_eq!(
        usage::parse_timestamp("2026-12-08T12:38:34.331-03:00").unwrap(),
        usage::parse_timestamp("2026-12-08T15:38:34.331Z").unwrap()
    );
    for bad in [
        "2026-12-08",
        "2026-13-01T00:00:00Z",
        "2026-12-08T25:00:00Z",
        "2026-12-08T10:00:00",
        "x",
    ] {
        assert!(usage::parse_timestamp(bad).is_err(), "{bad}");
    }
    let w = Window::parse("2026-12-08T18:03:09Z", "2026-12-08T18:05:18Z").unwrap();
    assert_eq!(w.secs(), 129);
    assert!(Window::parse(END, START).is_err());
}
