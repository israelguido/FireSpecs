mod common;

use common::fixture;
use firespecs::config::{Config, EngineKind};
use firespecs::{Error, ExitCode};

fn load_err(name: &str) -> String {
    let err = Config::load(&fixture(name)).unwrap_err();
    assert!(matches!(err, Error::Usage(_)), "{name}: {err:?}");
    assert_eq!(err.exit_code(), ExitCode::Usage);
    let msg = err.to_string();
    assert!(msg.contains(name), "{name}: message lacks file: {msg}");
    msg
}

#[test]
fn defaults_are_mock_required_tests_and_no_auto_commit() {
    let config = Config::default();
    assert_eq!(config.engine.kind, EngineKind::Mock);
    assert!(config.tests.required);
    assert!(!config.git.auto_commit);
    assert_eq!(config.project.spec_dir, ".spec");
}

#[test]
fn valid_fixture_loads_every_field() {
    let config = Config::load(&fixture("valid.toml")).unwrap();
    assert_eq!(config.project.name, "sample");
    assert_eq!(config.project.spec_dir, "specs");
    assert_eq!(config.engine.kind, EngineKind::Mock);
    assert_eq!(config.tests.command, "make test");
    assert!(!config.tests.required);
    assert!(config.git.auto_commit);
}

#[test]
fn minimal_fixture_takes_defaults() {
    let config = Config::load(&fixture("minimal.toml")).unwrap();
    assert_eq!(config.project.name, "sample");
    assert_eq!(config.engine.kind, EngineKind::Mock);
    assert!(config.tests.required);
    assert!(!config.git.auto_commit);
}

#[test]
fn malformed_fixture_is_usage_error_with_file() {
    let msg = load_err("malformed.toml");
    assert!(msg.contains("line 1"), "{msg}");
}

#[test]
fn invalid_type_fixture_points_at_field() {
    let msg = load_err("invalid_type.toml");
    assert!(msg.contains("auto_commit"), "{msg}");
    assert!(msg.contains("bool"), "{msg}");
}

#[test]
fn unknown_engine_is_rejected() {
    let msg = load_err("unknown_engine.toml");
    assert!(msg.contains("skynet"), "{msg}");
}

#[test]
fn missing_file_is_usage_error() {
    let err = Config::load(&fixture("does-not-exist.toml")).unwrap_err();
    assert_eq!(err.exit_code(), ExitCode::Usage);
}
