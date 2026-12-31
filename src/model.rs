use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ImportKind {
    Internal,
    Package,
    Builtin,
    System,
    Unresolved,
}

/// Confidence that an extracted import is a real dependency.
///
/// * `High`   — the hit starts in executable code (static import syntax).
/// * `Medium` — the hit is a syntax-allowed dynamic form (`require(...)`,
///   `import(...)`) whose specifier is a string literal.
/// * `Low`    — reserved for mask-zone / heuristic hits; no built-in adapter
///   emits it today, but gate tiering treats it like `Medium`.
///
/// Serialized in snake_case (`"high"` / `"medium"` / `"low"`). Old JSON that
/// lacks the field deserializes to `High`, matching the pre-confidence
/// behaviour.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ImportConfidence {
    High,
    Medium,
    Low,
}

impl Default for ImportConfidence {
    fn default() -> Self {
        Self::High
    }
}

impl ImportConfidence {
    /// Lower-case label used in finding evidence (`confidence=medium`).
    pub fn as_label(self) -> &'static str {
        match self {
            ImportConfidence::High => "high",
            ImportConfidence::Medium => "medium",
            ImportConfidence::Low => "low",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ImportRef {
    pub specifier: String,
    pub line: usize,
    pub kind: ImportKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resolved: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    pub language: String,
    /// Confidence tier for this import. Missing in old JSON => `High`.
    #[serde(default)]
    pub confidence: ImportConfidence,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SourceFile {
    pub path: String,
    pub language: String,
    pub loc: usize,
    pub module: String,
    pub is_test: bool,
    pub imports: Vec<ImportRef>,
    pub exports: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ModuleInfo {
    pub id: String,
    pub path: String,
    pub name: String,
    pub files: Vec<String>,
    pub loc: usize,
    pub fan_in: usize,
    pub fan_out: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Capabilities {
    pub imports: bool,
    pub exports: bool,
    pub complexity: bool,
    pub package_graph: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LanguageCoverage {
    pub language: String,
    pub adapter: String,
    pub files: usize,
    pub capabilities: Capabilities,
    pub checks_applied: Vec<String>,
    pub checks_not_applied: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub files_scanned: usize,
    pub source_files: usize,
    pub test_files: usize,
    pub loc: usize,
    pub modules: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProjectMap {
    pub schema_version: String,
    pub generated_at: String,
    pub repo_name: String,
    pub commit: Option<String>,
    pub stats: Stats,
    pub languages: BTreeMap<String, usize>,
    pub modules: Vec<ModuleInfo>,
    pub files: Vec<SourceFile>,
    pub language_coverage: Vec<LanguageCoverage>,
    pub notes: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GraphNode {
    pub id: String,
    #[serde(rename = "type")]
    pub node_type: String,
    pub name: String,
    pub layer: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GraphEdge {
    pub from: String,
    pub to: String,
    #[serde(rename = "type")]
    pub edge_type: String,
    pub count: usize,
    pub evidence: String,
    pub confidence: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DependencyGraph {
    pub schema_version: String,
    pub generated_at: String,
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
    pub coverage: BTreeMap<String, bool>,
    pub coverage_gaps: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisResult {
    #[serde(skip)]
    pub root: String,
    pub project_map: ProjectMap,
    pub graph: DependencyGraph,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub id: String,
    pub fingerprint: String,
    pub rule_id: String,
    pub dimension: String,
    pub severity: String,
    pub title: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remediation: Option<String>,
    pub freshness: String,
    pub blocking: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GateSummary {
    pub id: String,
    pub mode: String,
    pub status: String,
    pub blocking: usize,
    pub advisory: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DimensionSummary {
    pub id: String,
    pub name: String,
    pub status: String,
    pub summary: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Metrics {
    pub files_scanned: usize,
    pub source_files: usize,
    pub modules: usize,
    pub source_loc: usize,
    pub test_files: usize,
    pub test_file_ratio: f64,
    pub cycles: usize,
    pub boundary_violations: usize,
    pub unresolved_imports: usize,
    pub max_file_lines: usize,
    pub languages: usize,
    pub secret_suspicions: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub findings: usize,
    pub new_findings: usize,
    pub existing_findings: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Provenance {
    pub tool: String,
    pub version: String,
    pub profile: String,
    pub baseline_used: bool,
    pub analysis_generated_at: String,
    /// SARIF files imported via `--sarif` (empty and omitted when none were imported).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sarif_sources: Vec<String>,
}

/// Result of one configured external command gate that was actually executed
/// (`atlas assess --run-commands` / `atlas gate --run-commands`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExecutedCheck {
    /// Configured command id, e.g. `typecheck`.
    pub id: String,
    /// Shell command line exactly as configured.
    pub command: String,
    /// `pass` | `fail` | `timeout`.
    pub status: String,
    /// Process exit code, when one was observed (`null` for timeouts / spawn errors).
    pub exit_code: Option<i32>,
    /// Wall-clock duration in milliseconds.
    pub duration_ms: u64,
    /// Bounded tail of combined stdout + stderr (see `output_truncated`).
    pub output_tail: String,
    /// True when older output was dropped from `output_tail`.
    #[serde(default)]
    pub output_truncated: bool,
    /// Whether this check was configured as required.
    #[serde(default)]
    pub required: bool,
    /// Dimension from the command configuration (default `correctness`).
    #[serde(default)]
    pub dimension: String,
}

/// Evidence coverage for the external command gates that back an assessment.
///
/// `requiredCommands` are the configured command ids with `required: true`;
/// `executedRequired` are those actually present in `executedChecks` this run
/// (a `fail` / `timeout` result still counts as executed/measured, while
/// `missingRequired` only lists required ids that were never run).
/// `evidenceComplete` is true iff at least one required command is configured
/// and none is missing. Under `verification.strict == true` an incomplete
/// coverage turns an otherwise clean assessment into `UNKNOWN`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct VerificationCoverage {
    pub strict: bool,
    pub required_commands: Vec<String>,
    pub executed_required: Vec<String>,
    pub missing_required: Vec<String>,
    pub evidence_complete: bool,
    pub reasons: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Assessment {
    pub schema_version: String,
    pub generated_at: String,
    pub repo_name: String,
    pub commit: Option<String>,
    pub verdict: String,
    pub blocking_count: usize,
    pub advisory_count: usize,
    pub totals: Totals,
    pub gates: Vec<GateSummary>,
    pub dimensions: Vec<DimensionSummary>,
    pub metrics: Metrics,
    pub findings: Vec<Finding>,
    /// External command gates actually executed for this assessment (empty unless `--run-commands`).
    #[serde(default)]
    pub executed_checks: Vec<ExecutedCheck>,
    /// Verification evidence coverage. `serde(default)` keeps older
    /// `assessment.json` documents (without this field) deserializable.
    #[serde(default)]
    pub verification: VerificationCoverage,
    pub unknowns: Vec<String>,
    pub provenance: Provenance,
}
