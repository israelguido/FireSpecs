use std::process::{Command, Output};

use firespecs::{Error, ExitCode};

fn firespecs(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_firespecs"))
        .args(args)
        .output()
        .expect("failed to run firespecs binary")
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn help_exits_0_and_lists_subcommands() {
    let out = firespecs(&["--help"]);
    assert_eq!(out.status.code(), Some(0));
    let text = stdout(&out);
    assert!(text.contains("init"), "help missing `init`: {text}");
    assert!(text.contains("doctor"), "help missing `doctor`: {text}");
}

#[test]
fn unknown_subcommand_exits_2_with_message() {
    let out = firespecs(&["bogus"]);
    assert_eq!(out.status.code(), Some(ExitCode::Usage.code() as i32));
    let err = stderr(&out);
    assert!(err.contains("unrecognized subcommand"), "stderr: {err}");
    assert!(err.contains("bogus"), "stderr: {err}");
}

#[test]
fn unknown_flag_exits_2() {
    let out = firespecs(&["--nope"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("--nope"));
}

#[test]
fn missing_subcommand_exits_2() {
    let out = firespecs(&[]);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("Usage"));
}

#[test]
fn unimplemented_subcommands_do_not_report_success() {
    for cmd in ["init", "doctor"] {
        let out = firespecs(&[cmd]);
        assert_eq!(out.status.code(), Some(1), "`{cmd}` exit code");
        assert!(
            stderr(&out).contains("not implemented"),
            "`{cmd}` stderr: {}",
            stderr(&out)
        );
    }
}

#[test]
fn exit_code_contract_values() {
    assert_eq!(ExitCode::Success.code(), 0);
    assert_eq!(ExitCode::Failure.code(), 1);
    assert_eq!(ExitCode::Usage.code(), 2);
    assert_eq!(ExitCode::Blocked.code(), 3);
    assert_eq!(ExitCode::Interrupted.code(), 130);
}

#[test]
fn errors_map_to_contract_codes() {
    assert_eq!(Error::Failure("x".into()).exit_code(), ExitCode::Failure);
    assert_eq!(Error::Usage("x".into()).exit_code(), ExitCode::Usage);
    assert_eq!(Error::Blocked("x".into()).exit_code(), ExitCode::Blocked);
    assert_eq!(Error::NotImplemented("init").exit_code(), ExitCode::Failure);
    let io = std::io::Error::other("disk");
    assert_eq!(Error::from(io).exit_code(), ExitCode::Failure);
}

#[test]
fn run_dispatch_reports_not_implemented() {
    let err = firespecs::run(firespecs::Command::Init).unwrap_err();
    assert!(matches!(err, Error::NotImplemented("init")));
    assert_eq!(err.exit_code(), ExitCode::Failure);
}
