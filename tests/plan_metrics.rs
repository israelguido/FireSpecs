mod common;

use std::fs;
use std::path::PathBuf;

use common::TempDir;
use firespecs::plan_metrics::{self, Commit, Cost, Elapsed, MetricsRow, Tokens, COLUMNS, HEADING};
use firespecs::{Error, ExitCode};

fn plan(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/plans")
        .join(name)
}

fn text(name: &str) -> String {
    fs::read_to_string(plan(name)).unwrap()
}

fn row(ticket: &str, secs: u64, tokens: u64, cost: Cost, commit: &str) -> MetricsRow {
    MetricsRow {
        ticket: ticket.into(),
        elapsed: Elapsed(secs),
        tokens: Tokens(tokens),
        cost,
        commit: Commit::new(commit).unwrap(),
    }
}

fn usage_err(result: firespecs::Result<impl std::fmt::Debug>) -> String {
    let err = result.unwrap_err();
    assert!(matches!(err, Error::Usage(_)), "{err:?}");
    assert_eq!(err.exit_code(), ExitCode::Usage);
    err.to_string()
}

// ---- formats (AC-T1.1) -----------------------------------------------------

#[test]
fn values_format_as_specified() {
    assert_eq!(Elapsed(3723).to_string(), "1h 02m 03s");
    assert_eq!(Elapsed(59).to_string(), "0h 00m 59s");
    assert_eq!(Elapsed(100 * 3600).to_string(), "100h 00m 00s");
    assert_eq!(Tokens(1_234_567).to_string(), "1.234.567");
    assert_eq!(Tokens(999).to_string(), "999");
    assert_eq!(Tokens(1000).to_string(), "1.000");
    assert_eq!(Tokens(0).to_string(), "0");
    assert_eq!(Cost::Cents(340).to_string(), "~$3.40");
    assert_eq!(Cost::Cents(5).to_string(), "~$0.05");
    assert_eq!(Cost::Unknown.to_string(), "?");
    let full = "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678";
    assert_eq!(Commit::new(full).unwrap().as_str(), "a1b2c3d");
    assert!(Commit::new("xyz").is_err());
    assert_eq!(COLUMNS, ["#", "Tempo", "Tokens", "Custo (USD)", "Commit"]);
}

#[test]
fn read_parses_rows() {
    let rows = plan_metrics::read_file(&plan("with_metrics.plan.md"))
        .unwrap()
        .unwrap();
    assert_eq!(
        rows,
        vec![
            row("T1", 3723, 1_234_567, Cost::Cents(340), "a1b2c3d"),
            row("T3", 59, 999, Cost::Unknown, "0000000"),
        ]
    );
}

#[test]
fn read_without_section_is_none() {
    assert_eq!(
        plan_metrics::read_file(&plan("no_metrics.plan.md")).unwrap(),
        None
    );
}

// ---- writing (AC-T1.2) -----------------------------------------------------

#[test]
fn upsert_creates_section_after_tickets_and_keeps_the_rest() {
    let before = text("no_metrics.plan.md");
    let r = row("T2", 3723, 1_234_567, Cost::Cents(340), "a1b2c3d");
    let after = plan_metrics::upsert(&before, "p", &r).unwrap();

    let section = format!(
        "{HEADING}\n\n| # | Tempo | Tokens | Custo (USD) | Commit |\n| --- | --- | --- | --- | --- |\n\
         | T2 | 1h 02m 03s | 1.234.567 | ~$3.40 | a1b2c3d |\n\n"
    );
    let split = before.find("## T1 · First").unwrap();
    let expected = format!("{}{section}{}", &before[..split], &before[split..]);
    assert_eq!(after, expected);
    assert_eq!(plan_metrics::read(&after, "p").unwrap().unwrap(), vec![r]);
}

#[test]
fn upsert_replaces_only_the_ticket_row() {
    let before = text("with_metrics.plan.md");
    let r = row("T1", 7, 42, Cost::Cents(1), "fffffff");
    let after = plan_metrics::upsert(&before, "p", &r).unwrap();
    let old = "| T1 | 1h 02m 03s | 1.234.567 | ~$3.40 | a1b2c3d |";
    let new = "| T1 | 0h 00m 07s | 42 | ~$0.01 | fffffff |";
    assert_eq!(after, before.replace(old, new));
}

#[test]
fn upsert_inserts_new_row_in_ticket_order() {
    let before = text("with_metrics.plan.md");
    let r = row("T2", 60, 5, Cost::Unknown, "abcdef0");
    let after = plan_metrics::upsert(&before, "p", &r).unwrap();
    let t1 = "| T1 | 1h 02m 03s | 1.234.567 | ~$3.40 | a1b2c3d |\n";
    let t2 = "| T2 | 0h 01m 00s | 5 | ? | abcdef0 |\n";
    assert_eq!(after, before.replace(t1, &format!("{t1}{t2}")));
}

#[test]
fn upsert_preserves_crlf_and_trailing_bytes() {
    let lf = text("with_metrics.plan.md");
    let crlf = lf.replace('\n', "\r\n");
    let r = row("T1", 7, 42, Cost::Cents(1), "fffffff");
    let after = plan_metrics::upsert(&crlf, "p", &r).unwrap();
    let expected = crlf.replace(
        "| T1 | 1h 02m 03s | 1.234.567 | ~$3.40 | a1b2c3d |",
        "| T1 | 0h 00m 07s | 42 | ~$0.01 | fffffff |",
    );
    assert_eq!(after, expected);
    assert!(!after.replace("\r\n", "").contains('\n'), "mixed endings");

    // New section in a CRLF file uses CRLF too.
    let crlf_plain = text("no_metrics.plan.md").replace('\n', "\r\n");
    let after = plan_metrics::upsert(&crlf_plain, "p", &r).unwrap();
    assert!(!after.replace("\r\n", "").contains('\n'), "mixed endings");
    assert!(after.contains("## Métricas\r\n\r\n| # | Tempo"));
}

#[test]
fn upsert_at_end_of_file_without_trailing_newline() {
    let base = text("no_metrics.plan.md");
    let cut = base.find("\n## T1 · First").unwrap();
    let before = base[..cut].trim_end().to_owned(); // ends at the last ticket row, no newline
    assert!(!before.ends_with('\n'));
    let r = row("T1", 1, 1, Cost::Cents(0), "1234567");
    let after = plan_metrics::upsert(&before, "p", &r).unwrap();
    assert!(after.starts_with(&before));
    assert_eq!(
        &after[before.len()..],
        "\n\n## Métricas\n\n| # | Tempo | Tokens | Custo (USD) | Commit |\n| --- | --- | --- | --- | --- |\n\
         | T1 | 0h 00m 01s | 1 | ~$0.00 | 1234567 |\n"
    );
    assert!(plan_metrics::read(&after, "p").unwrap().is_some());
}

#[test]
fn upsert_rejects_ticket_not_in_plan() {
    let msg = usage_err(plan_metrics::upsert(
        &text("no_metrics.plan.md"),
        "plan.md",
        &row("T7", 1, 1, Cost::Unknown, "1234567"),
    ));
    assert!(msg.contains("T7"), "{msg}");
    assert!(msg.contains("plan.md"), "{msg}");
}

#[test]
fn write_file_is_atomic_and_leaves_no_temp_file() {
    let tmp = TempDir::new();
    let path = tmp.path().join("sample.plan.md");
    fs::copy(plan("with_metrics.plan.md"), &path).unwrap();
    let r = row("T2", 60, 5, Cost::Unknown, "abcdef0");
    plan_metrics::write_file(&path, &r).unwrap();
    let rows = plan_metrics::read_file(&path).unwrap().unwrap();
    assert!(rows.contains(&r));
    let names: Vec<_> = fs::read_dir(tmp.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(names, vec!["sample.plan.md"]);
}

#[test]
fn write_file_with_invalid_plan_changes_nothing() {
    let tmp = TempDir::new();
    let path = tmp.path().join("bad.plan.md");
    fs::copy(plan("malformed_metrics.plan.md"), &path).unwrap();
    let before = fs::read(&path).unwrap();
    let r = row("T1", 1, 1, Cost::Unknown, "1234567");
    usage_err(plan_metrics::write_file(&path, &r));
    assert_eq!(fs::read(&path).unwrap(), before);
}

// ---- invalid input (AC-T1.3) -----------------------------------------------

#[test]
fn unknown_ticket_row_is_usage_error_with_line() {
    let msg = usage_err(plan_metrics::read_file(&plan("unknown_ticket.plan.md")));
    assert!(msg.contains("unknown_ticket.plan.md:15"), "{msg}");
    assert!(msg.contains("T9"), "{msg}");
}

#[test]
fn malformed_value_is_usage_error_with_line_and_field() {
    let msg = usage_err(plan_metrics::read_file(&plan("malformed_metrics.plan.md")));
    assert!(msg.contains("malformed_metrics.plan.md:15"), "{msg}");
    assert!(msg.contains("Tempo"), "{msg}");
    assert!(msg.contains("62 minutes"), "{msg}");
}

#[test]
fn other_malformed_cases() {
    let base = text("with_metrics.plan.md");
    let cases = [
        (
            "| T1 | 1h 02m 03s | 1.234.567 | ~$3.40 | a1b2c3d |",
            "| T1 | 1h 60m 03s | 1 | ~$3.40 | a1b2c3d |",
            "Tempo",
        ),
        (
            "| T1 | 1h 02m 03s | 1.234.567 | ~$3.40 | a1b2c3d |",
            "| T1 | 1h 02m 03s | 1,234,567 | ~$3.40 | a1b2c3d |",
            "Tokens",
        ),
        (
            "| T1 | 1h 02m 03s | 1.234.567 | ~$3.40 | a1b2c3d |",
            "| T1 | 1h 02m 03s | 1 | $3.40 | a1b2c3d |",
            "Custo",
        ),
        (
            "| T1 | 1h 02m 03s | 1.234.567 | ~$3.40 | a1b2c3d |",
            "| T1 | 1h 02m 03s | 1 | ~$3.4 | a1b2c3d |",
            "Custo",
        ),
        (
            "| T1 | 1h 02m 03s | 1.234.567 | ~$3.40 | a1b2c3d |",
            "| T1 | 1h 02m 03s | 1 | ~$3.40 | A1B2C3D |",
            "Commit",
        ),
        (
            "| T1 | 1h 02m 03s | 1.234.567 | ~$3.40 | a1b2c3d |",
            "| T1 | 1h 02m 03s | 1 | ~$3.40 |",
            "cells",
        ),
        (
            "| T3 | 0h 00m 59s | 999 | ? | 0000000 |",
            "| T1 | 0h 00m 59s | 999 | ? | 0000000 |",
            "duplicate",
        ),
        (
            "| # | Tempo | Tokens | Custo (USD) | Commit |",
            "| # | Time | Tokens | Custo (USD) | Commit |",
            "expected columns",
        ),
    ];
    for (old, new, want) in cases {
        let bad = base.replace(old, new);
        assert_ne!(bad, base, "case did not apply: {new}");
        let msg = usage_err(plan_metrics::read(&bad, "p.md"));
        assert!(msg.contains(want), "{new}: {msg}");
        assert!(msg.contains("p.md:"), "{new}: {msg}");
    }
}

#[test]
fn plan_without_tickets_section_is_usage_error() {
    let msg = usage_err(plan_metrics::read(
        "# Plan\n\nStatus: APPROVED 2026-12-08\n",
        "p.md",
    ));
    assert!(msg.contains("## Tickets"), "{msg}");
}

#[test]
fn repository_plans_read_without_error() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/plans");
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.to_string_lossy().ends_with(".plan.md") {
            plan_metrics::read_file(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        }
    }
}
