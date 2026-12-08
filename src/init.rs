//! `firespecs init`: create the configuration and spec templates without
//! overwriting anything.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use crate::config::{Config, CONFIG_FILE, DEFAULT_SPEC_DIR};
use crate::error::Result;

/// Spec templates, relative to the spec directory.
pub const SPEC_TEMPLATES: [(&str, &str); 3] = [
    (
        "init/project-description.md",
        include_str!("templates/project-description.md"),
    ),
    (
        "init/project-phases.md",
        include_str!("templates/project-phases.md"),
    ),
    (
        "init/user-stories.md",
        include_str!("templates/user-stories.md"),
    ),
];

/// What `init` did with each file, as paths relative to the root.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct InitReport {
    pub created: Vec<PathBuf>,
    pub skipped: Vec<PathBuf>,
}

/// Initialize `root`. Existing files are left byte-for-byte untouched. When
/// `firespecs.toml` already exists it must parse, and its `spec_dir` is used.
pub fn init(root: &Path) -> Result<InitReport> {
    let config_path = root.join(CONFIG_FILE);
    let spec_dir = if config_path.exists() {
        Config::load(&config_path)?.project.spec_dir
    } else {
        DEFAULT_SPEC_DIR.to_owned()
    };

    let mut report = InitReport::default();
    let config_text = default_config_text(&project_name(root));
    write_new(root, Path::new(CONFIG_FILE), &config_text, &mut report)?;
    for (rel, body) in SPEC_TEMPLATES {
        write_new(root, &Path::new(&spec_dir).join(rel), body, &mut report)?;
    }
    Ok(report)
}

/// Default `firespecs.toml` for a project.
pub fn default_config_text(name: &str) -> String {
    let name = toml::Value::String(name.to_owned());
    format!(
        "# FireSpecs configuration.\n\
         \n\
         [project]\n\
         name = {name}\n\
         spec_dir = \"{DEFAULT_SPEC_DIR}\"\n\
         \n\
         [engine]\n\
         # Phase 1 only supports the offline mock engine.\n\
         kind = \"mock\"\n\
         \n\
         [tests]\n\
         command = \"{cmd}\"\n\
         required = true\n\
         \n\
         [git]\n\
         auto_commit = false\n",
        cmd = crate::config::DEFAULT_TEST_COMMAND,
    )
}

fn project_name(root: &Path) -> String {
    root.canonicalize()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_default()
}

/// Create `rel` under `root` only if nothing exists there yet.
fn write_new(root: &Path, rel: &Path, body: &str, report: &mut InitReport) -> Result<()> {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    match OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(mut file) => {
            file.write_all(body.as_bytes())?;
            report.created.push(rel.to_path_buf());
        }
        Err(err) if err.kind() == ErrorKind::AlreadyExists => {
            report.skipped.push(rel.to_path_buf());
        }
        Err(err) => return Err(err.into()),
    }
    Ok(())
}
