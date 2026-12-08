//! Typed `firespecs.toml` configuration.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// Configuration file name, looked up at the repository root.
pub const CONFIG_FILE: &str = "firespecs.toml";

/// Default directory that holds the specs.
pub const DEFAULT_SPEC_DIR: &str = ".spec";

/// Default test command.
pub const DEFAULT_TEST_COMMAND: &str = "cargo test";

/// Root of `firespecs.toml`. Missing sections and fields take their defaults.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub project: ProjectConfig,
    pub engine: EngineConfig,
    pub tests: TestsConfig,
    pub git: GitConfig,
    pub metrics: MetricsConfig,
}

/// `[project]` section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ProjectConfig {
    /// Project name; `init` uses the directory name.
    pub name: String,
    /// Directory that holds the specs, relative to the repository root.
    pub spec_dir: String,
}

impl Default for ProjectConfig {
    fn default() -> Self {
        Self {
            name: String::new(),
            spec_dir: DEFAULT_SPEC_DIR.to_owned(),
        }
    }
}

/// `[engine]` section.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EngineConfig {
    pub kind: EngineKind,
}

/// Engines FireSpecs can drive. Phase 1 only ships the mock engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EngineKind {
    /// Offline engine that needs no credentials.
    #[default]
    Mock,
}

/// `[tests]` section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TestsConfig {
    /// Command that runs the project's test suite.
    pub command: String,
    /// Whether a passing test run is required.
    pub required: bool,
}

impl Default for TestsConfig {
    fn default() -> Self {
        Self {
            command: DEFAULT_TEST_COMMAND.to_owned(),
            required: true,
        }
    }
}

/// `[git]` section.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GitConfig {
    /// Commit automatically after a step. Off by default.
    pub auto_commit: bool,
}

/// `[metrics]` section.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MetricsConfig {
    /// Extra Claude Code configuration directories to read session logs from,
    /// besides `CLAUDE_CONFIG_DIR` (or `~/.claude`). `~` expands to the home
    /// directory.
    pub claude_dirs: Vec<String>,
}

impl Config {
    /// Parse configuration text. `origin` names the source in error messages.
    pub fn parse(text: &str, origin: &str) -> Result<Self> {
        toml::from_str(text).map_err(|err| Error::Usage(format!("{origin}: {err}")))
    }

    /// Read and parse a configuration file. A missing or unreadable file is a
    /// configuration error.
    pub fn load(path: &Path) -> Result<Self> {
        let origin = path.display().to_string();
        let text = std::fs::read_to_string(path)
            .map_err(|err| Error::Usage(format!("{origin}: cannot read file: {err}")))?;
        Self::parse(&text, &origin)
    }
}
