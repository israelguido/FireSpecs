//! `firespecs ticket approve | move | unapprove` and the `## Fila` section.

mod common;

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

use common::TempDir;
use firespecs::plan_metrics::{self, Commit, Elapsed, MetricsRow, Tokens};
use firespecs::queue::{self, Entry, Outcome};

const PLAN: &str = "# Plan: demo

Status: APPROVED 2026-12-01 (nenhum ticket iniciado)
Slug: `demo`

## Tickets

| # | What it delivers | Satisfies | Blocked by | Owner | Status |
| --- | --- | --- | --- | --- | --- |
| T1 | One | AC-T1.1 | — | agent | COMPLETE (ok) |
| T2 | Two | AC-T2.1 | T1 | agent | TO-DO |
| T3 | Three | AC-T3.1 | — | agent | TO-DO |
| T4 | Four | AC-T4.1 | T2, T3 | agent | TO-DO |
| T5 | Five | AC-T5.1 | — | agent | BLOCKED (waiting) |
| T6 | Six | AC-T6.1 | — | agent | IN PROGRESS |

## T1 · One

- **AC-T1.1**: one.
";

const DAY: &str = "2026-12-08";

fn approve(text: &str, id: &str) -> String {
    let (out, outcome) = queue::approve(text, "demo", id, DAY).unwrap();
    assert!(matches!(outcome, Outcome::Changed(_)), "{outcome:?}");
    out
}

fn ids(text: &str) -> Vec<String> {
    queue::read(text, "demo")
        .unwrap()
        .into_iter()
        .map(|e| e.ticket)
        .collect()
}

fn usage(r: firespecs::error::Result<(String, Outcome)>) -> String {
    match r {
        Err(firespecs::error::Error::Usage(m)) => m,
        other => panic!("expected a usage error, got {other:?}"),
    }
}

#[test]
fn approving_adds_a_fila_section_after_the_tickets_and_nothing_else() {
    let out = approve(PLAN, "T3");
    let expected = PLAN.replace(
        "| T6 | Six | AC-T6.1 | — | agent | IN PROGRESS |\n\n",
        "| T6 | Six | AC-T6.1 | — | agent | IN PROGRESS |\n\n## Fila\n\n1. T3 — aprovado 2026-12-08\n\n",
    );
    assert_eq!(out, expected);
    let out = approve(&out, "T5");
    assert!(out.contains(
        "## Fila\n\n1. T3 — aprovado 2026-12-08\n2. T5 — aprovado 2026-12-08\n\n## T1 · One"
    ));
    // The tickets table is untouched.
    assert_eq!(
        plan_metrics::tickets(&out, "demo").unwrap(),
        plan_metrics::tickets(PLAN, "demo").unwrap()
    );
}

#[test]
fn approving_again_changes_nothing() {
    let once = approve(PLAN, "T3");
    let (twice, outcome) = queue::approve(&once, "demo", "T3", "2030-01-01").unwrap();
    assert_eq!(twice, once);
    match outcome {
        Outcome::Unchanged(why, q) => {
            assert!(why.contains("already in the queue at position 1"), "{why}");
            assert_eq!(
                q,
                vec![Entry {
                    ticket: "T3".into(),
                    approved: DAY.into()
                }]
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn refusals_name_the_reason() {
    let awaiting = PLAN.replace(
        "Status: APPROVED 2026-12-01 (nenhum ticket iniciado)",
        "Status: AWAITING APPROVAL 2026-12-01",
    );
    assert!(usage(queue::approve(&awaiting, "demo", "T3", DAY))
        .contains("only be queued on an APPROVED plan"));
    assert!(usage(queue::approve(PLAN, "demo", "T9", DAY)).contains("no ticket T9"));
    assert!(usage(queue::approve(PLAN, "demo", "T6", DAY))
        .contains("`IN PROGRESS`; only TO-DO or BLOCKED"));
    assert!(usage(queue::approve(PLAN, "demo", "T1", DAY)).contains("`COMPLETE (ok)`"));
    assert!(
        usage(queue::move_to(PLAN, "demo", "T3", 1)).contains("not in the queue; approve it first")
    );
    let q = approve(PLAN, "T3");
    assert!(usage(queue::move_to(&q, "demo", "T3", 2)).contains("outside the queue (1 to 1)"));
    assert!(usage(queue::move_to(&q, "demo", "T3", 0)).contains("outside the queue"));
}

#[test]
fn moving_up_and_down_renumbers() {
    let mut q = PLAN.to_owned();
    for id in ["T3", "T5", "T2"] {
        q = approve(&q, id);
    }
    assert_eq!(ids(&q), ["T3", "T5", "T2"]);
    let (up, _) = queue::move_to(&q, "demo", "T2", 1).unwrap();
    assert_eq!(ids(&up), ["T2", "T3", "T5"]);
    assert!(up.contains(
        "1. T2 — aprovado 2026-12-08\n2. T3 — aprovado 2026-12-08\n3. T5 — aprovado 2026-12-08\n"
    ));
    let (down, _) = queue::move_to(&up, "demo", "T2", 3).unwrap();
    assert_eq!(ids(&down), ["T3", "T5", "T2"]);
    let (same, outcome) = queue::move_to(&down, "demo", "T2", 3).unwrap();
    assert_eq!(same, down);
    assert!(matches!(outcome, Outcome::Unchanged(..)));
}

#[test]
fn a_ticket_cannot_pass_a_blocker_that_is_not_complete() {
    // T4 is blocked by T2 and T3.
    let mut q = PLAN.to_owned();
    for id in ["T2", "T3", "T4"] {
        q = approve(&q, id);
    }
    let err = usage(queue::move_to(&q, "demo", "T4", 1));
    assert!(
        err.contains("T4 cannot come before T2: T4 is blocked by T2, which is TO-DO"),
        "{err}"
    );
    let err = usage(queue::move_to(&q, "demo", "T2", 3));
    assert!(err.contains("T4 cannot come before T2"), "{err}");
    // T2's blocker T1 is COMPLETE and not queued: T2 can go anywhere before T4.
    let (ok, _) = queue::move_to(&q, "demo", "T3", 1).unwrap();
    assert_eq!(ids(&ok), ["T3", "T2", "T4"]);
    // Approving a blocker after its dependent puts it just before the dependent.
    let only4 = {
        let x = approve(PLAN, "T3");
        let x = approve(&x, "T2");
        let x = approve(&x, "T4");
        queue::unapprove(&x, "demo", "T3").unwrap().0
    };
    let back = approve(&only4, "T3");
    assert_eq!(ids(&back), ["T2", "T3", "T4"]);
}

#[test]
fn unapproving_removes_and_an_empty_queue_gives_the_plan_back() {
    let q = approve(&approve(PLAN, "T3"), "T5");
    let (one, _) = queue::unapprove(&q, "demo", "T3").unwrap();
    assert_eq!(ids(&one), ["T5"]);
    assert!(one.contains("## Fila\n\n1. T5 — aprovado 2026-12-08\n\n## T1"));
    let (none, _) = queue::unapprove(&one, "demo", "T5").unwrap();
    assert_eq!(none, PLAN);
    let (again, outcome) = queue::unapprove(&none, "demo", "T5").unwrap();
    assert_eq!(again, PLAN);
    assert!(matches!(outcome, Outcome::Unchanged(ref w, _) if w.contains("not in the queue")));
}

#[test]
fn crlf_plans_keep_crlf() {
    let crlf = PLAN.replace('\n', "\r\n");
    let q = approve(&crlf, "T3");
    assert!(q.contains("\r\n## Fila\r\n\r\n1. T3 — aprovado 2026-12-08\r\n\r\n## T1"));
    assert!(!q.replace("\r\n", "").contains('\n'));
    assert_eq!(queue::unapprove(&q, "demo", "T3").unwrap().0, crlf);
}

#[test]
fn the_queue_lives_with_metrics_tickets_fila_metricas() {
    let row = MetricsRow {
        ticket: "T1".into(),
        elapsed: Elapsed(60),
        tokens: Tokens(10),
        cost: plan_metrics::Cost::Unknown,
        commit: Commit::new("abc1234").unwrap(),
    };
    // Metrics first, then a queue: the queue goes between the tickets and the metrics.
    let m = plan_metrics::upsert(PLAN, "demo", &row).unwrap();
    let mq = approve(&m, "T3");
    let (t, f, me) = (
        mq.find("## Tickets").unwrap(),
        mq.find("## Fila").unwrap(),
        mq.find("## Métricas").unwrap(),
    );
    assert!(t < f && f < me, "{mq}");
    assert_eq!(
        plan_metrics::read(&mq, "demo").unwrap(),
        plan_metrics::read(&m, "demo").unwrap()
    );
    assert_eq!(queue::unapprove(&mq, "demo", "T3").unwrap().0, m);
    // A queue first, then metrics: the metrics still come after the queue.
    let q = approve(PLAN, "T3");
    let qm = plan_metrics::upsert(&q, "demo", &row).unwrap();
    assert!(
        qm.find("## Fila").unwrap() < qm.find("## Métricas").unwrap(),
        "{qm}"
    );
    assert_eq!(ids(&qm), ["T3"]);
}

#[test]
fn a_plan_ending_with_the_tickets_table_round_trips() {
    let end = PLAN
        .split("\n## T1 · One")
        .next()
        .unwrap()
        .trim_end()
        .to_owned()
        + "\n";
    let q = approve(&end, "T3");
    assert!(q.ends_with("| T6 | Six | AC-T6.1 | — | agent | IN PROGRESS |\n\n## Fila\n\n1. T3 — aprovado 2026-12-08\n"));
    assert_eq!(queue::unapprove(&q, "demo", "T3").unwrap().0, end);
}

#[test]
fn unknown_lines_in_fila_are_an_error() {
    let bad = approve(PLAN, "T3").replace("1. T3 — aprovado 2026-12-08", "- T3 maybe");
    let err = usage(queue::approve(&bad, "demo", "T5", DAY));
    assert!(err.contains("expected `N. T# — aprovado <date>`"), "{err}");
}

// ---- the binary ---------------------------------------------------------------

fn repo(text: &str) -> (TempDir, PathBuf) {
    let tmp = TempDir::new();
    fs::create_dir_all(tmp.path().join("docs/plans")).unwrap();
    let path = tmp.path().join("docs/plans/demo.plan.md");
    fs::write(&path, text).unwrap();
    (tmp, path)
}

fn fs_(tmp: &TempDir, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_firespecs"))
        .args(args)
        .current_dir(tmp.path())
        .output()
        .unwrap()
}

fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

#[test]
fn cli_approve_move_unapprove() {
    let (tmp, path) = repo(PLAN);
    let f = "docs/plans/demo.plan.md";
    let o = fs_(&tmp, &["ticket", "approve", f, "t3"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    assert!(text(&o).contains("  1. T3 — aprovado"), "{}", text(&o));
    assert!(text(&o).contains("not committed"));
    let o = fs_(&tmp, &["ticket", "approve", f, "T5"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    let o = fs_(&tmp, &["ticket", "move", f, "T5", "--to", "1"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    assert_eq!(ids(&fs::read_to_string(&path).unwrap()), ["T5", "T3"]);
    let o = fs_(&tmp, &["ticket", "approve", f, "T3"]);
    assert_eq!(o.status.code(), Some(0));
    assert!(
        text(&o).contains("already in the queue at position 2; nothing changed"),
        "{}",
        text(&o)
    );
    let o = fs_(&tmp, &["ticket", "approve", f, "T6"]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o));
    let o = fs_(&tmp, &["ticket", "approve", f, "X1"]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o));
    assert!(text(&o).contains("is not a ticket id"));
    let before = fs::read_to_string(&path).unwrap();
    let o = fs_(&tmp, &["ticket", "move", f, "T3", "--to", "9"]);
    assert_eq!(o.status.code(), Some(2));
    assert_eq!(fs::read_to_string(&path).unwrap(), before);
    for id in ["T5", "T3"] {
        let o = fs_(&tmp, &["ticket", "unapprove", f, id]);
        assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    }
    assert_eq!(fs::read_to_string(&path).unwrap(), PLAN);
    let names: Vec<_> = fs::read_dir(tmp.path().join("docs/plans"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names.len(), 1, "a temporary file was left: {names:?}");
    let o = fs_(&tmp, &["ticket", "approve", "README.md", "T3"]);
    assert_eq!(o.status.code(), Some(2));
}
