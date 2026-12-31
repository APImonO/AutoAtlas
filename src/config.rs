use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub use crate::policy::{AllowedEdgeRule, ForbiddenEdgeRule, LockedContractRule};
use crate::policy::{load_policy, merge_policy_into_config};

pub const AUTODIR: &str = ".autoatlas";
pub const CONFIG_REL: &str = ".autoatlas/quality.yaml";

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Thresholds {
    pub max_file_lines: usize,
}

impl Default for Thresholds {
    fn default() -> Self {
        Self { max_file_lines: 400 }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Architecture {
    pub boundaries: Vec<BoundaryRule>,
    /// Module-level forbidden edges. Also fed from `.autoatlas/structure-policy.yaml` by `load_config`.
    pub forbid_edges: Vec<ForbiddenEdgeRule>,
    /// Module-pair exceptions; exempt both glob `boundaries` and `forbidEdges`.
    /// Also fed from `.autoatlas/structure-policy.yaml` by `load_config`.
    pub allow_edges: Vec<AllowedEdgeRule>,
    /// Content-hash locks over a module's files. Also fed from `.autoatlas/structure-policy.yaml`.
    pub locked_contracts: Vec<LockedContractRule>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct BoundaryRule {
    pub id: String,
    pub from: String,
    pub deny: Vec<String>,
    pub message: Option<String>,
}

impl Default for BoundaryRule {
    fn default() -> Self {
        Self { id: String::new(), from: String::new(), deny: vec![], message: None }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Gates {
    pub cycles: String,
    pub boundary: String,
    pub unresolved_import: String,
    pub large_file: String,
    pub secret: String,
    pub module_without_tests: String,
    /// How to treat `Medium` / `Low` confidence unresolved imports
    /// (`warn` | `block` | `off`, default `warn`). High-confidence unresolved
    /// imports always follow `unresolvedImport`. Missing in old YAML => `warn`.
    pub unresolved_import_confidence: String,
}

impl Default for Gates {
    fn default() -> Self {
        Self {
            cycles: "block".into(),
            boundary: "block".into(),
            unresolved_import: "block".into(),
            large_file: "warn".into(),
            secret: "block".into(),
            module_without_tests: "off".into(),
            unresolved_import_confidence: "warn".into(),
        }
    }
}

/// A configured external command gate (`.autoatlas/quality.yaml` -> `commands:`).
///
/// Commands are only ever executed when the caller opts in (`--run-commands` on
/// `atlas assess` / `atlas gate`). `command` is a shell string: it runs through
/// `cmd /C` on Windows and `sh -c` on Unix-like platforms, with the repository
/// root as the working directory.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct CommandGate {
    /// Stable identifier, used in `executedChecks[].id` and the finding rule id `command.<id>`.
    pub id: String,
    /// Shell command line, e.g. `npm run typecheck`.
    pub command: String,
    /// Wall-clock timeout in seconds (fractions allowed, e.g. 0.5 for tests). Default 120.
    pub timeout_secs: f64,
    /// Required commands block the gate when they fail or time out; optional ones are advisory. Default true.
    pub required: bool,
    /// Dimension reported on the finding, e.g. correctness, security, test-strength. Default correctness.
    pub dimension: String,
}

impl Default for CommandGate {
    fn default() -> Self {
        Self {
            id: String::new(),
            command: String::new(),
            timeout_secs: 120.0,
            required: true,
            dimension: "correctness".into(),
        }
    }
}

/// Verification evidence semantics (`.autoatlas/quality.yaml` -> `verification:`).
///
/// `strict: false` (the default) keeps the legacy verdict rules so existing
/// configurations behave exactly as before. `strict: true` makes a missing
/// required-command execution an `UNKNOWN` verdict instead of a silent `PASS`.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct VerificationPolicy {
    /// When true, a clean assessment (no blocking findings) can only be
    /// `PASS` / `PASS_WITH_ADVISORY` if at least one required command gate is
    /// configured AND every required command was actually executed this run.
    pub strict: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    pub schema_version: String,
    pub profile: String,
    pub exclude: Vec<String>,
    pub thresholds: Thresholds,
    pub architecture: Architecture,
    pub gates: Gates,
    /// Opt-in external command gates. Never executed unless `--run-commands` is passed.
    pub commands: Vec<CommandGate>,
    /// When `strict` is true, evidence coverage (required commands executed)
    /// participates in the verdict; see `docs/QUALITY_GATES.md`.
    pub verification: VerificationPolicy,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            schema_version: "0.2".into(),
            profile: "universal".into(),
            exclude: vec![],
            thresholds: Thresholds::default(),
            architecture: Architecture::default(),
            gates: Gates::default(),
            commands: vec![],
            verification: VerificationPolicy::default(),
        }
    }
}

impl Config {
    pub fn gate_mode(&self, key: &str) -> &str {
        match key {
            "cycles" => &self.gates.cycles,
            "boundary" => &self.gates.boundary,
            "unresolvedImport" => &self.gates.unresolved_import,
            "unresolvedImportConfidence" => &self.gates.unresolved_import_confidence,
            "largeFile" => &self.gates.large_file,
            "secret" => &self.gates.secret,
            "moduleWithoutTests" => &self.gates.module_without_tests,
            _ => "off",
        }
    }
}

pub fn load_config(root: &Path) -> Result<Config> {
    let path = root.join(CONFIG_REL);
    let mut cfg = if path.exists() {
        let text = fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
        serde_yaml::from_str::<Config>(&text).with_context(|| format!("parse {}", CONFIG_REL))?
    } else {
        // A missing quality.yaml must NOT short-circuit: `.autoatlas/structure-policy.yaml`
        // can still carry forbid/allow/lock rules written by Studio, and they must be enforced.
        Config::default()
    };
    let policy = load_policy(root)?;
    merge_policy_into_config(&mut cfg, &policy);
    Ok(cfg)
}

pub fn config_template() -> &'static str {
    r#"# AutoAtlas quality policy (language-agnostic core, v0.2)
schemaVersion: "0.2"
profile: universal

# Extra exclude globs (repo-relative, POSIX). node_modules / .git / target / dist are always excluded.
exclude: []

thresholds:
  maxFileLines: 400

architecture:
  boundaries: []
  # - id: billing-no-auth-internal
  #   from: "**/billing/**"
  #   deny: ["**/auth/internal/**"]
  #   message: "billing must use the public auth API, not internals"

# gate modes: block | warn | off
gates:
  cycles: block
  boundary: block
  unresolvedImport: block
  # Confidence tier for unresolved imports. High-confidence unresolved imports
  # always follow `unresolvedImport` above. Medium/Low-confidence ones (dynamic
  # `require(...)` / `import(...)` string arguments that do not resolve, etc.)
  # are governed by this key:
  #   warn (default) = advisory only, never block
  #   block          = block like a High-confidence unresolved import
  #   off            = emit no finding for Medium/Low unresolved imports
  # If `unresolvedImport` is `off`, no unresolvedImport findings are emitted at all.
  unresolvedImportConfidence: warn
  largeFile: warn
  secret: block
  moduleWithoutTests: off

# Verification evidence semantics.
# strict: false (default) = legacy verdict rules (backwards compatible):
#   static findings alone decide PASS / PASS_WITH_ADVISORY; unexecuted commands
#   are listed under unknowns but never change a clean verdict.
# verification.strict=true = evidence-aware, fail-closed verdict:
#   at least one required command gate must be configured AND every required
#   command must actually have been executed (`--run-commands`) before a clean
#   assessment can be PASS / PASS_WITH_ADVISORY. Missing evidence -> UNKNOWN.
#   Blocking findings always win -> BLOCKED.
# Every assessment records `verification` coverage either way:
#   strict, requiredCommands, executedRequired, missingRequired,
#   evidenceComplete, reasons.
verification:
  strict: false

# External command gates (opt-in, disabled by default).
# They run ONLY when `--run-commands` is passed to `atlas assess` / `atlas gate`.
# Each command is a shell string executed from the repository root
# (Windows: cmd /C, Unix-like: sh -c) with a wall-clock timeout (seconds, default 120).
# required: true (default) -> non-zero exit or timeout adds a blocking finding
#                            with rule id `command.<id>` and can yield verdict BLOCKED.
# required: false          -> the failure is recorded as an advisory finding only.
# Command failures are never suppressed by the baseline.
# Output is captured (stdout + stderr) and only a bounded tail is kept in
# `executedChecks[].outputTail` (4000 chars, `outputTruncated` tells you if it was cut).
commands: []
#  - id: typecheck
#    command: "npm run typecheck"
#    timeoutSecs: 120
#    required: true
#    dimension: correctness
#  - id: unit-tests
#    command: "npm test -- --runInBand"
#    timeoutSecs: 300
#    required: false
#    dimension: test-strength
"#
}

pub fn write_config_if_missing(root: &Path, force: bool) -> Result<(bool, PathBuf)> {
    let target = root.join(CONFIG_REL);
    if target.exists() && !force {
        return Ok((false, target));
    }
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&target, config_template())?;
    Ok((true, target))
}
