//! Typed `firespecs.toml` configuration.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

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
    /// `[pricing."<model>"]` tables. They replace the built-in price of that
    /// model (see `crate::pricing`) or add a model it does not know.
    pub pricing: BTreeMap<String, ModelPrice>,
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

/// Prices of one model, in USD per million tokens. All five are required.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelPrice {
    pub input: Price,
    pub output: Price,
    pub cache_write_5m: Price,
    pub cache_write_1h: Price,
    pub cache_read: Price,
}

/// A price in USD per million tokens, kept as whole micro-dollars so cost
/// math is exact. Written in TOML as a number: `4`, `0.2`, `12.50`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Price(u64);

impl Price {
    /// Price from micro-dollars per million tokens.
    pub const fn from_micros(micros: u64) -> Self {
        Price(micros)
    }

    /// Price from USD per million tokens. `None` if negative, not finite or
    /// absurdly large.
    pub fn from_usd(usd: f64) -> Option<Self> {
        if !usd.is_finite() || usd < 0.0 || usd > 1_000_000.0 {
            return None;
        }
        Some(Price((usd * 1_000_000.0).round() as u64))
    }

    /// Micro-dollars per million tokens.
    pub const fn micros(self) -> u64 {
        self.0
    }
}

impl fmt::Display for Price {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0 as f64 / 1_000_000.0)
    }
}

impl Serialize for Price {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_f64(self.0 as f64 / 1_000_000.0)
    }
}

impl<'de> Deserialize<'de> for Price {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct Usd;
        impl serde::de::Visitor<'_> for Usd {
            type Value = f64;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a number of USD per million tokens, such as 4 or 0.25")
            }
            fn visit_i64<E: serde::de::Error>(self, v: i64) -> std::result::Result<f64, E> {
                Ok(v as f64)
            }
            fn visit_u64<E: serde::de::Error>(self, v: u64) -> std::result::Result<f64, E> {
                Ok(v as f64)
            }
            fn visit_f64<E: serde::de::Error>(self, v: f64) -> std::result::Result<f64, E> {
                Ok(v)
            }
        }
        let usd = d.deserialize_any(Usd)?;
        Price::from_usd(usd).ok_or_else(|| {
            serde::de::Error::custom(format!(
                "invalid price {usd}: expected USD per million tokens, from 0 to 1000000"
            ))
        })
    }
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
