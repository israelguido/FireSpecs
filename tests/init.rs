mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use common::{fixture, TempDir};
use firespecs::config::{Config, EngineKind, CONFIG_FILE};

const SPEC_FILES: [&str; 3] = [
    ".spec/init/project-description.md",
    ".spec/init/project-phases.md",
    ".spec/init/user-stories.md",
];

fn run_init(dir: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_firespecs"))
        .arg("init")
        .current_dir(dir)
        .output()
        .expect("failed to run firespecs")
}

/// Every file under `dir` with its bytes.
fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(base: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(base, &path, out);
            } else {
                let rel = path.strip_prefix(base).unwrap().to_path_buf();
                out.insert(rel, fs::read(&path).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

#[test]
fn init_in_empty_dir_creates_loadable_config_and_templates() {
    let tmp = TempDir::new();
    let out = run_init(tmp.path());
    assert_eq!(out.status.code(), Some(0), "{out:?}");

    let config = Config::load(&tmp.path().join(CONFIG_FILE)).unwrap();
    assert_eq!(config.engine.kind, EngineKind::Mock);
    assert!(config.tests.required);
    assert!(!config.git.auto_commit);
    assert_eq!(config.project.spec_dir, ".spec");
    let dir_name = tmp.path().file_name().unwrap().to_str().unwrap();
    assert_eq!(config.project.name, dir_name);

    for file in SPEC_FILES {
        let path = tmp.path().join(file);
        assert!(path.is_file(), "missing {file}");
        assert!(!fs::read(&path).unwrap().is_empty(), "empty {file}");
    }
    let files = snapshot(tmp.path());
    assert_eq!(files.len(), 1 + SPEC_FILES.len(), "{:?}", files.keys());
}

#[test]
fn second_init_preserves_everything_byte_for_byte() {
    let tmp = TempDir::new();
    assert_eq!(run_init(tmp.path()).status.code(), Some(0));
    // The user edits the generated files.
    fs::write(
        tmp.path().join(CONFIG_FILE),
        "[project]\nname = \"edited\"\n# mine\n",
    )
    .unwrap();
    fs::write(tmp.path().join(SPEC_FILES[0]), "my own description\n").unwrap();
    let before = snapshot(tmp.path());

    let out = run_init(tmp.path());
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(snapshot(tmp.path()), before);
    assert!(String::from_utf8_lossy(&out.stdout).contains("already exists"));
}

#[test]
fn init_with_preexisting_user_files_keeps_them_and_fills_the_rest() {
    let tmp = TempDir::new();
    let own_config = fs::read(fixture("valid.toml")).unwrap(); // spec_dir = "specs"
    fs::write(tmp.path().join(CONFIG_FILE), &own_config).unwrap();
    fs::create_dir_all(tmp.path().join("specs/init")).unwrap();
    let own_phases = b"\xEF\xBB\xBFmy phases\r\nno trailing newline";
    fs::write(tmp.path().join("specs/init/project-phases.md"), own_phases).unwrap();

    let out = run_init(tmp.path());
    assert_eq!(out.status.code(), Some(0), "{out:?}");

    assert_eq!(fs::read(tmp.path().join(CONFIG_FILE)).unwrap(), own_config);
    assert_eq!(
        fs::read(tmp.path().join("specs/init/project-phases.md")).unwrap(),
        own_phases
    );
    assert!(tmp
        .path()
        .join("specs/init/project-description.md")
        .is_file());
    assert!(tmp.path().join("specs/init/user-stories.md").is_file());
    assert!(!tmp.path().join(".spec").exists());
}

#[test]
fn init_with_invalid_existing_config_exits_2_and_writes_nothing() {
    for name in ["malformed.toml", "invalid_type.toml"] {
        let tmp = TempDir::new();
        fs::copy(fixture(name), tmp.path().join(CONFIG_FILE)).unwrap();
        let before = snapshot(tmp.path());

        let out = run_init(tmp.path());
        assert_eq!(out.status.code(), Some(2), "{name}: {out:?}");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains(CONFIG_FILE), "{name}: {stderr}");
        assert_eq!(snapshot(tmp.path()), before, "{name}");
    }
}

#[test]
fn generated_config_escapes_project_name() {
    let text = firespecs::init::default_config_text("we\"ird \\ name");
    let config = Config::parse(&text, "generated").unwrap();
    assert_eq!(config.project.name, "we\"ird \\ name");
}
