use anyhow::Result;
use globset::{Glob, GlobSet, GlobSetBuilder};
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::config::{BoundaryRule, Config, AUTODIR};
use crate::graph::find_file_cycles;
use crate::model::*;
use crate::policy::normalize_module_ref;
use crate::quality;
use crate::util::*;

pub fn baseline_path(root: &Path) -> PathBuf {
    root.join(AUTODIR).join("baseline.json")
}

pub fn load_baseline(root: &Path) -> Option<BTreeSet<String>> {
    let v = read_json(&baseline_path(root))?;
    let arr = v.get("fingerprints")?.as_array()?;
    Some(arr.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
}

pub fn write_baseline(root: &Path, fingerprints: &[String]) -> Result<PathBuf> {
    let p = baseline_path(root);
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut fps: Vec<String> = fingerprints.to_vec();
    fps.sort();
    fps.dedup();
    let v = serde_json::json!({"schemaVersion": "0.2", "createdAt": now_iso(), "fingerprints": fps});
    fs::write(&p, serde_json::to_string_pretty(&v)? + "\n")?;
    Ok(p)
}

fn secret_patterns() -> &'static Vec<(&'static str, Regex)> {
    static P: OnceLock<Vec<(&'static str, Regex)>> = OnceLock::new();
    P.get_or_init(|| {
        vec![
            ("aws-access-key", Regex::new(r"\bAKIA[0-9A-Z]{16}\b").unwrap()),
            ("stripe-secret-key", Regex::new(r"\bsk_(?:live|test)_[0-9A-Za-z]{16,}\b").unwrap()),
            ("github-token", Regex::new(r"\bgh[pousr]_[A-Za-z0-9]{30,}\b").unwrap()),
            ("private-key", Regex::new(r"-----BEGIN (?:RSA |EC |OPENSSH |DSA )?PRIVATE KEY-----").unwrap()),
            ("openai-api-key", Regex::new(r"\bsk-[A-Za-z0-9_-]{20,}\b").unwrap()),
        ]
    })
}

fn severity_rank(s: &str) -> usize {
    match s {
        "critical" => 0,
        "high" => 1,
        "medium" => 2,
        "low" => 3,
        _ => 4,
    }
}

/// Short one-line title derived from a message (used for imported SARIF findings).
fn short_title(message: &str) -> String {
    let first = message.lines().next().unwrap_or(message).trim();
    let mut out: String = first.chars().take(120).collect();
    if first.chars().count() > 120 {
        out.push_str("...");
    }
    if out.is_empty() {
        "External finding".to_string()
    } else {
        out
    }
}

fn globset_of(patterns: &[String], extra: Option<&str>) -> Option<GlobSet> {
    let mut b = GlobSetBuilder::new();
    let mut any = false;
    if let Some(e) = extra {
        if let Ok(g) = Glob::new(e) {
            b.add(g);
            any = true;
        }
    }
    for p in patterns {
        if let Ok(g) = Glob::new(p) {
            b.add(g);
            any = true;
        }
    }
    if any { b.build().ok() } else { None }
}

pub struct FindingInput {
    pub rule_id: &'static str,
    pub dimension: &'static str,
    pub severity: &'static str,
    pub title: &'static str,
    pub message: String,
    pub file: Option<String>,
    pub line: Option<usize>,
    pub evidence: Option<String>,
    pub remediation: Option<String>,
    pub fingerprint: String,
}

fn gate_keys() -> [&'static str; 6] {
    ["cycles", "boundary", "unresolvedImport", "largeFile", "secret", "moduleWithoutTests"]
}

fn push_finding(out: &mut Vec<Finding>, config: &Config, baseline: Option<&BTreeSet<String>>, input: FindingInput) {
    let mode = config.gate_mode(input.rule_id);
    push_finding_with_mode(out, baseline, mode, input);
}

/// Same as [`push_finding`] but with an explicit mode. Used by confidence
/// tiering: Medium/Low unresolved imports are governed by
/// `gates.unresolvedImportConfidence` instead of `gates.unresolvedImport`.
fn push_finding_with_mode(
    out: &mut Vec<Finding>,
    baseline: Option<&BTreeSet<String>>,
    mode: &str,
    input: FindingInput,
) {
    if mode == "off" {
        return;
    }
    let is_existing = baseline.map(|b| b.contains(&input.fingerprint)).unwrap_or(false);
    let freshness = if is_existing { "existing" } else { "new" };
    let blocking = mode == "block" && !is_existing;
    out.push(Finding {
        id: format!("F-{}", short_hash(&input.fingerprint)),
        fingerprint: input.fingerprint,
        rule_id: input.rule_id.to_string(),
        dimension: input.dimension.to_string(),
        severity: input.severity.to_string(),
        title: input.title.to_string(),
        message: input.message,
        file: input.file,
        line: input.line,
        evidence: input.evidence,
        remediation: input.remediation,
        freshness: freshness.to_string(),
        blocking,
    });
}

/// Opt-in switches for [`assess_repo_with_options`]. Default = the classic
/// static, side-effect-free assessment (no commands are executed, no SARIF is imported).
#[derive(Clone, Debug, Default)]
pub struct AssessOptions {
    /// Execute the `commands:` configured in `.autoatlas/quality.yaml` from the repository root.
    pub run_commands: bool,
    /// SARIF 2.1.0 files to import as external findings (in order; duplicates by fingerprint are dropped).
    pub sarif_files: Vec<PathBuf>,
}

/// Static assessment with the default options: no external command is run and
/// no SARIF file is imported. Kept signature-compatible for existing callers
/// (MCP server, Studio, baseline, prompts).
pub fn assess_repo(
    root: &Path,
    analysis: &AnalysisResult,
    config: &Config,
    baseline: Option<&BTreeSet<String>>,
    generated_at: Option<String>,
) -> Result<Assessment> {
    assess_repo_with_options(root, analysis, config, baseline, generated_at, &AssessOptions::default())
}

/// Full assessment: static findings plus optional external command gates
/// (`options.run_commands`) and imported SARIF 2.1.0 results (`options.sarif_files`).
pub fn assess_repo_with_options(
    root: &Path,
    analysis: &AnalysisResult,
    config: &Config,
    baseline: Option<&BTreeSet<String>>,
    generated_at: Option<String>,
    options: &AssessOptions,
) -> Result<Assessment> {
    let pm = &analysis.project_map;
    let generated_at = generated_at.unwrap_or_else(now_iso);
    let baseline_ref = baseline;
    let abs_root = if Path::new(&analysis.root).is_absolute() { PathBuf::from(&analysis.root) } else { root.to_path_buf() };

    let mut findings: Vec<Finding> = Vec::new();

    // ---- cycles ----
    let cycles = find_file_cycles(&pm.files);
    let raw_cycles = cycles.len();
    for cyc in &cycles {
        let first = &cyc[0];
        let culprit = pm.files.iter().find(|f| &f.path == first).and_then(|f| {
            f.imports.iter().find(|i| i.kind == ImportKind::Internal && i.resolved.as_ref().map(|r| cyc.contains(r)).unwrap_or(false))
        });
        let line = culprit.map(|c| c.line);
        let evidence = match culprit {
            Some(c) => Some(format!("{}:{} imports {}", first, c.line, c.specifier)),
            None => None,
        };
        push_finding(&mut findings, config, baseline_ref, FindingInput {
            rule_id: "cycles",
            dimension: "architecture",
            severity: "high",
            title: "Circular dependency",
            message: format!("Circular dependency detected: {}", cyc.join(" ↔ ")),
            file: Some(first.clone()),
            line,
            evidence,
            remediation: Some("Break the cycle by extracting a shared contract, inverting one dependency through an interface, or moving shared types to a lower layer.".into()),
            fingerprint: format!("cycle:{}", cyc.join("|")),
        });
    }

    // ---- structure policy lookups (module-level forbid / allow / lock rules) ----
    // file path -> owning module, used to turn a resolved Internal import into a module edge.
    let file_module: BTreeMap<&str, &str> =
        pm.files.iter().map(|f| (f.path.as_str(), f.module.as_str())).collect();
    // Module pairs explicitly allowed by `architecture.allowEdges` (quality.yaml or structure policy).
    let allow_pairs: BTreeSet<(String, String)> = config
        .architecture
        .allow_edges
        .iter()
        .map(|a| (normalize_module_ref(&a.from), normalize_module_ref(&a.to)))
        .collect();
    let edge_allowed = |from_module: &str, to_module: &str| -> bool {
        allow_pairs.contains(&(normalize_module_ref(from_module), normalize_module_ref(to_module)))
    };

    // ---- boundaries ----
    let boundary_checks: Vec<(BoundaryRule, Option<GlobSet>, GlobSet)> = config
        .architecture
        .boundaries
        .iter()
        .filter_map(|b| {
            let from_set = globset_of(&[], Some(&b.from));
            let deny_set = globset_of(&b.deny, None)?;
            Some((b.clone(), from_set, deny_set))
        })
        .collect();
    let mut boundary_count = 0usize;
    for f in &pm.files {
        for imp in &f.imports {
            if imp.kind != ImportKind::Internal {
                continue;
            }
            let resolved = match &imp.resolved {
                Some(r) => r,
                None => continue,
            };
            // An allowEdges module-pair exception also exempts glob boundary rules.
            if let Some(resolved_module) = file_module.get(resolved.as_str()) {
                if edge_allowed(&f.module, resolved_module) {
                    continue;
                }
            }
            for (rule, from_set, deny_set) in &boundary_checks {
                if !from_set.as_ref().map(|s| s.is_match(&f.path)).unwrap_or(false) {
                    continue;
                }
                if !deny_set.is_match(resolved) {
                    continue;
                }
                boundary_count += 1;
                push_finding(&mut findings, config, baseline_ref, FindingInput {
                    rule_id: "boundary",
                    dimension: "architecture",
                    severity: "high",
                    title: "Boundary violation",
                    message: format!(
                        "{} imports {}, which is denied by boundary \"{}\".{}",
                        f.path,
                        resolved,
                        rule.id,
                        rule.message.as_ref().map(|m| format!(" {}", m)).unwrap_or_default()
                    ),
                    file: Some(f.path.clone()),
                    line: Some(imp.line),
                    evidence: Some(format!("{}:{} → {} ({})", f.path, imp.line, imp.specifier, resolved)),
                    remediation: Some("Depend on the boundary's public API instead, or move the shared contract to an allowed package.".into()),
                    fingerprint: format!("boundary:{}:{}:{}", rule.id, f.path, resolved),
                });
            }
        }
    }

    // ---- module-level forbidden edges (structure policy / architecture.forbidEdges) ----
    // A module pair `(f.module, resolved_module)` is a violation when it matches a forbid rule,
    // unless the same pair is explicitly allowed (allowEdges is an exception to forbid too).
    for rule in &config.architecture.forbid_edges {
        let from_module = normalize_module_ref(&rule.from);
        let to_module = normalize_module_ref(&rule.to);
        if from_module.is_empty() || to_module.is_empty() || from_module == to_module {
            continue;
        }
        let rule_id = if rule.id.trim().is_empty() {
            format!("forbid:{}->{}", from_module, to_module)
        } else {
            rule.id.clone()
        };
        for f in &pm.files {
            if normalize_module_ref(&f.module) != from_module {
                continue;
            }
            for imp in &f.imports {
                if imp.kind != ImportKind::Internal {
                    continue;
                }
                let resolved = match &imp.resolved {
                    Some(r) => r,
                    None => continue,
                };
                let target_module = match file_module.get(resolved.as_str()) {
                    Some(m) => *m,
                    None => continue,
                };
                if normalize_module_ref(target_module) != to_module {
                    continue;
                }
                if edge_allowed(&f.module, target_module) {
                    continue;
                }
                boundary_count += 1;
                push_finding(&mut findings, config, baseline_ref, FindingInput {
                    rule_id: "boundary",
                    dimension: "architecture",
                    severity: "high",
                    title: "Forbidden edge violation",
                    message: format!(
                        "Forbidden edge {} → {}: {} imports {}, violating rule \"{}\".{}",
                        from_module,
                        to_module,
                        f.path,
                        resolved,
                        rule_id,
                        rule.note.as_ref().map(|n| format!(" {}", n)).unwrap_or_default()
                    ),
                    file: Some(f.path.clone()),
                    line: Some(imp.line),
                    evidence: Some(format!(
                        "{}:{} → {} ({}) [rule {}]",
                        f.path, imp.line, imp.specifier, resolved, rule_id
                    )),
                    remediation: Some("Remove this dependency, depend on an allowed public API or interface, or record an explicit allowEdge exception if the dependency is intentional.".into()),
                    fingerprint: format!("forbid-edge:{}:{}:{}", rule_id, f.path, resolved),
                });
            }
        }
    }

    // ---- locked contracts (content-hash locks; checked even when the file is no longer in the map) ----
    // The rule list carries its own paths, so a deleted / renamed file is reported as missing
    // instead of silently disappearing from the check.
    for rule in &config.architecture.locked_contracts {
        let module = normalize_module_ref(&rule.module);
        for (path, expected) in &rule.files {
            let actual: Option<String> = fs::read(abs_root.join(path)).ok().map(|bytes| sha256_hex(&bytes));
            let matches = actual
                .as_deref()
                .map(|a| a.eq_ignore_ascii_case(expected.trim()))
                .unwrap_or(false);
            if matches {
                continue;
            }
            boundary_count += 1;
            let expected_summary: String = expected.chars().take(12).collect();
            let (state, found_summary) = match actual.as_deref() {
                Some(a) => ("changed", format!("{}…", a.chars().take(12).collect::<String>())),
                None => ("missing or unreadable", "missing or unreadable".to_string()),
            };
            push_finding(&mut findings, config, baseline_ref, FindingInput {
                rule_id: "boundary",
                dimension: "architecture",
                severity: "high",
                title: "Locked contract changed",
                message: format!(
                    "Locked contract for module \"{}\" is {}: file {} expected sha256 {}… but found {}{}.",
                    module,
                    state,
                    path,
                    expected_summary,
                    found_summary,
                    rule.locked_at.as_ref().map(|t| format!(" (locked at {})", t)).unwrap_or_default()
                ),
                file: Some(path.clone()),
                line: None,
                evidence: Some(format!(
                    "module {} | path {} | expected sha256 {} | found {}",
                    module,
                    path,
                    expected,
                    actual.as_deref().unwrap_or("<missing or unreadable>")
                )),
                remediation: Some("Restore the locked file to its recorded content, or re-lock the module in Studio (lockContract) if the change is intentional.".into()),
                fingerprint: format!("locked-contract:{}:{}:{}", module, path, expected),
            });
        }
    }

    // ---- unresolved imports (confidence-tiered) ----
    // High-confidence unresolved imports follow `gates.unresolvedImport`
    // exactly as before (default: block). Medium/Low-confidence ones follow
    // `gates.unresolvedImportConfidence` (default: warn -> advisory finding).
    // `unresolvedImport: off` remains the master switch and silences all tiers.
    let mut unresolved_count = 0usize;
    let base_unresolved_mode = config.gate_mode("unresolvedImport").to_string();
    let confidence_mode = config.gates.unresolved_import_confidence.as_str();
    for f in &pm.files {
        for imp in &f.imports {
            if imp.kind != ImportKind::Unresolved {
                continue;
            }
            unresolved_count += 1;
            match imp.confidence {
                ImportConfidence::High => {
                    // Classic path: unchanged message, evidence, severity and
                    // fingerprint so all pre-confidence behaviour is preserved.
                    push_finding(&mut findings, config, baseline_ref, FindingInput {
                        rule_id: "unresolvedImport",
                        dimension: "correctness",
                        severity: "high",
                        title: "Unresolved import",
                        message: format!("Cannot resolve import \"{}\" from {}.", imp.specifier, f.path),
                        file: Some(f.path.clone()),
                        line: Some(imp.line),
                        evidence: Some(format!("{}:{} imports {}", f.path, imp.line, imp.specifier)),
                        remediation: Some("Fix the import path, create the missing module, or remove the import.".into()),
                        fingerprint: format!("unresolved:{}:{}", f.path, imp.specifier),
                    });
                }
                other => {
                    // `unresolvedImport: off` is the master switch for the rule.
                    if base_unresolved_mode == "off" {
                        continue;
                    }
                    // Only Medium/Low reach here. `block` makes them block like
                    // the legacy rule; `off` emits nothing; anything else
                    // (including the default `warn`) is advisory-only.
                    let mode = match confidence_mode {
                        "block" => "block",
                        "off" => continue,
                        _ => "warn",
                    };
                    let label = other.as_label();
                    let severity = match other {
                        ImportConfidence::Medium => "medium",
                        ImportConfidence::Low => "low",
                        ImportConfidence::High => "high",
                    };
                    push_finding_with_mode(&mut findings, baseline_ref, mode, FindingInput {
                        rule_id: "unresolvedImport",
                        dimension: "correctness",
                        severity,
                        title: "Unresolved import",
                        message: format!(
                            "Cannot resolve {} confidence import \"{}\" from {} (dynamic/low-confidence form); gate policy treats it as {}.",
                            label, imp.specifier, f.path, mode
                        ),
                        file: Some(f.path.clone()),
                        line: Some(imp.line),
                        evidence: Some(format!(
                            "{}:{} imports {} | confidence={}",
                            f.path, imp.line, imp.specifier, label
                        )),
                        remediation: Some("Confirm the dynamic import target exists, fix the path, or adjust gates.unresolvedImportConfidence.".into()),
                        fingerprint: format!("unresolved:{}:{}", f.path, imp.specifier),
                    });
                }
            }
        }
    }

    // ---- large files ----
    let mut max_file_lines = 0usize;
    for f in &pm.files {
        max_file_lines = max_file_lines.max(f.loc);
        if f.loc > config.thresholds.max_file_lines {
            push_finding(&mut findings, config, baseline_ref, FindingInput {
                rule_id: "largeFile",
                dimension: "architecture",
                severity: "medium",
                title: "Large source file",
                message: format!("{} has {} lines (limit {}).", f.path, f.loc, config.thresholds.max_file_lines),
                file: Some(f.path.clone()),
                line: None,
                evidence: Some(format!("{}: {} LOC", f.path, f.loc)),
                remediation: Some("Split responsibilities into smaller modules before adding more logic to this file.".into()),
                fingerprint: format!("large-file:{}", f.path),
            });
        }
    }

    // ---- secrets ----
    let mut secret_count = 0usize;
    for f in &pm.files {
        let text = match fs::read_to_string(abs_root.join(&f.path)) {
            Ok(t) => t,
            Err(_) => continue,
        };
        for (name, regex) in secret_patterns() {
            for m in regex.find_iter(&text) {
                let line = line_of(&text, m.start());
                secret_count += 1;
                push_finding(&mut findings, config, baseline_ref, FindingInput {
                    rule_id: "secret",
                    dimension: "security",
                    severity: "high",
                    title: "Possible hard-coded secret",
                    message: format!("Possible {} detected in {}:{}.", name, f.path, line),
                    file: Some(f.path.clone()),
                    line: Some(line),
                    evidence: Some(format!("{}:{} (matched {}; value withheld)", f.path, line, name)),
                    remediation: Some("Remove the secret from source, rotate it, and load it from an environment variable or secret manager.".into()),
                    fingerprint: format!("secret:{}:{}:{}", f.path, name, line),
                });
            }
        }
    }

    // ---- module without tests (opt-in) ----
    for m in &pm.modules {
        let module_files: Vec<&SourceFile> = pm.files.iter().filter(|f| f.module == m.path).collect();
        let has_tests = module_files.iter().any(|f| f.is_test);
        let has_source = module_files.iter().any(|f| !f.is_test);
        if !has_source || has_tests {
            continue;
        }
        push_finding(&mut findings, config, baseline_ref, FindingInput {
            rule_id: "moduleWithoutTests",
            dimension: "test-strength",
            severity: "low",
            title: "Module without tests",
            message: format!("Module \"{}\" has no test file.", m.path),
            file: None,
            line: None,
            evidence: None,
            remediation: Some("Add focused tests for the module's public behaviour.".into()),
            fingerprint: format!("module-without-tests:{}", m.id),
        });
    }

    // ---- external command gates (opt-in: only when `--run-commands` / options.run_commands) ----
    let executed_checks: Vec<ExecutedCheck> = if options.run_commands {
        quality::run_command_gates(root, &config.commands)?
    } else {
        Vec::new()
    };
    for check in &executed_checks {
        if check.status == "pass" {
            continue;
        }
        let rule_id = format!("command.{}", check.id);
        let fingerprint = format!("command:{}:{}", check.id, check.command);
        let (title, message) = if check.status == "timeout" {
            let limit = config
                .commands
                .iter()
                .find(|c| c.id == check.id)
                .map(|c| c.timeout_secs)
                .unwrap_or(0.0);
            (
                "External command timed out".to_string(),
                format!(
                    "External command `{}` timed out after {} ms (timeoutSecs {}): {}",
                    check.id, check.duration_ms, limit, check.command
                ),
            )
        } else {
            match check.exit_code {
                Some(code) => (
                    "External command failed".to_string(),
                    format!(
                        "External command `{}` failed with exit code {} after {} ms: {}",
                        check.id, code, check.duration_ms, check.command
                    ),
                ),
                None => (
                    "External command failed".to_string(),
                    format!(
                        "External command `{}` failed without an exit code after {} ms: {}",
                        check.id, check.duration_ms, check.command
                    ),
                ),
            }
        };
        let exit_text = check.exit_code.map(|c| c.to_string()).unwrap_or_else(|| "n/a".to_string());
        let evidence = format!(
            "status: {} | exitCode: {} | durationMs: {} | required: {} | output tail: see Checks / executedChecks[]",
            check.status, exit_text, check.duration_ms, check.required
        );
        let remediation = if check.status == "timeout" {
            "Make the command finish inside timeoutSecs (or raise the limit deliberately), then re-run `atlas assess . --run-commands` / `atlas gate . --run-commands`. Command failures are not suppressed by the baseline.".to_string()
        } else {
            "Fix the cause of the failing command, then re-run `atlas assess . --run-commands` / `atlas gate . --run-commands`. Command failures are not suppressed by the baseline.".to_string()
        };
        // Command outcomes describe *this* run: never baseline-suppressed, always `new`.
        // Required failures block; optional failures stay advisory (severity is still high).
        findings.push(Finding {
            id: format!("F-{}", short_hash(&fingerprint)),
            fingerprint,
            rule_id,
            dimension: check.dimension.clone(),
            severity: "high".to_string(),
            title,
            message,
            file: None,
            line: None,
            evidence: Some(evidence),
            remediation: Some(remediation),
            freshness: "new".to_string(),
            blocking: check.required,
        });
    }

    // ---- external SARIF 2.1.0 results (opt-in: only when `--sarif` / options.sarif_files) ----
    let sarif_findings: Vec<quality::SarifFinding> = if options.sarif_files.is_empty() {
        Vec::new()
    } else {
        quality::import_sarif_files(&options.sarif_files)?
    };
    for sf in &sarif_findings {
        let is_existing = baseline_ref.map(|b| b.contains(&sf.fingerprint)).unwrap_or(false);
        let freshness = if is_existing { "existing" } else { "new" };
        let blocking = sf.blocking && !is_existing;
        let location = match (&sf.file, sf.line) {
            (Some(f), Some(l)) => format!("{}:{}", f, l),
            (Some(f), None) => f.clone(),
            _ => "(no location)".to_string(),
        };
        let evidence = format!("{} | imported from {} (SARIF ruleId: {})", location, sf.source, sf.rule_id);
        let (title, remediation) = if sf.rule_id == "invocation" {
            (
                "SARIF tool run was not successful".to_string(),
                "Inspect the external analyzer's log (the SARIF run reported executionSuccessful=false), fix the tool run and re-import a complete SARIF report.".to_string(),
            )
        } else {
            (
                short_title(&sf.message),
                "Fix the reported issue at the location above, then regenerate the SARIF report and re-import it with --sarif.".to_string(),
            )
        };
        findings.push(Finding {
            id: format!("F-{}", short_hash(&sf.fingerprint)),
            fingerprint: sf.fingerprint.clone(),
            rule_id: sf.finding_rule_id(),
            dimension: "external".to_string(),
            severity: sf.severity.to_string(),
            title,
            message: sf.message.clone(),
            file: sf.file.clone(),
            line: sf.line,
            evidence: Some(evidence),
            remediation: Some(remediation),
            freshness: freshness.to_string(),
            blocking,
        });
    }

    findings.sort_by(|a, b| {
        b.blocking
            .cmp(&a.blocking)
            .then(severity_rank(&a.severity).cmp(&severity_rank(&b.severity)))
            .then(a.file.cmp(&b.file))
            .then(a.line.cmp(&b.line))
            .then(a.rule_id.cmp(&b.rule_id))
            .then(a.fingerprint.cmp(&b.fingerprint))
    });

    let blocking_count = findings.iter().filter(|f| f.blocking).count();
    let advisory_count = findings.len() - blocking_count;
    let new_count = findings.iter().filter(|f| f.freshness == "new").count();
    let existing_count = findings.len() - new_count;

    // ---- verification evidence coverage (required command gates) ----
    // Coverage is recorded truthfully regardless of `verification.strict`; only
    // the verdict rule below is gated by strict so legacy configs keep their
    // exact old behaviour.
    let strict = config.verification.strict;
    let required_commands: Vec<String> = config
        .commands
        .iter()
        .filter(|c| c.required)
        .map(|c| c.id.clone())
        .collect();
    let executed_required: Vec<String> = executed_checks
        .iter()
        .filter(|c| c.required)
        .map(|c| c.id.clone())
        .collect();
    let missing_required: Vec<String> = required_commands
        .iter()
        .filter(|id| !executed_required.iter().any(|e| e == *id))
        .cloned()
        .collect();
    let evidence_complete = !required_commands.is_empty() && missing_required.is_empty();
    let mut verification_reasons: Vec<String> = Vec::new();
    if required_commands.is_empty() {
        if strict {
            verification_reasons
                .push("verification.strict=true but no required command gate is configured".to_string());
        } else {
            verification_reasons
                .push("no required command gate is configured; verification evidence is incomplete".to_string());
        }
    } else if !missing_required.is_empty() {
        verification_reasons.push(format!(
            "required command gates were not executed: {}; pass --run-commands",
            missing_required.join(", ")
        ));
    }

    // A failing required command / SARIF error must block even in an otherwise empty tree:
    // blocking findings take precedence over the "no source files -> UNKNOWN" rule.
    // With no blocking findings the previous precedence (UNKNOWN > advisory > PASS) is unchanged.
    // Strict verification adds one rule after the source-files check: missing
    // required-command evidence turns an otherwise clean assessment into UNKNOWN.
    let verdict = if blocking_count > 0 {
        "BLOCKED"
    } else if pm.stats.source_files == 0 {
        "UNKNOWN"
    } else if strict && !evidence_complete {
        "UNKNOWN"
    } else if !findings.is_empty() {
        "PASS_WITH_ADVISORY"
    } else {
        "PASS"
    };

    let mut gates: Vec<GateSummary> = Vec::new();
    for key in gate_keys() {
        let mode = if key == "unresolvedImport" {
            // Report the strictest configured unresolved rule: the classic
            // `unresolvedImport` mode governs High-confidence hits while
            // `unresolvedImportConfidence` may upgrade Medium/Low to block.
            let base = config.gate_mode(key);
            if base == "off" {
                "off".to_string()
            } else if base == "block" || config.gates.unresolved_import_confidence == "block" {
                "block".to_string()
            } else {
                base.to_string()
            }
        } else {
            config.gate_mode(key).to_string()
        };
        let related: Vec<&Finding> = findings.iter().filter(|f| f.rule_id == key).collect();
        let blocking = related.iter().filter(|f| f.blocking).count();
        let advisory = related.len() - blocking;
        let status = if mode == "off" {
            "off"
        } else if blocking > 0 {
            "fail"
        } else if !related.is_empty() {
            "warn"
        } else {
            "pass"
        };
        gates.push(GateSummary { id: key.to_string(), mode, status: status.to_string(), blocking, advisory });
    }

    // Dynamic gate rows only when the opt-in features were actually used, so the
    // classic six-gate table is byte-for-byte unchanged for default assessments.
    if !executed_checks.is_empty() {
        let related: Vec<&Finding> = findings.iter().filter(|f| f.rule_id.starts_with("command.")).collect();
        let blocking = related.iter().filter(|f| f.blocking).count();
        let advisory = related.len() - blocking;
        let mode = if executed_checks.iter().any(|c| c.required) { "block" } else { "warn" };
        let status = if blocking > 0 {
            "fail"
        } else if advisory > 0 {
            "warn"
        } else {
            "pass"
        };
        gates.push(GateSummary { id: "commands".to_string(), mode: mode.to_string(), status: status.to_string(), blocking, advisory });
    }
    if !options.sarif_files.is_empty() {
        let related: Vec<&Finding> = findings.iter().filter(|f| f.rule_id.starts_with("sarif.")).collect();
        let blocking = related.iter().filter(|f| f.blocking).count();
        let advisory = related.len() - blocking;
        let status = if blocking > 0 {
            "fail"
        } else if advisory > 0 {
            "warn"
        } else {
            "pass"
        };
        gates.push(GateSummary { id: "sarif".to_string(), mode: "block".to_string(), status: status.to_string(), blocking, advisory });
    }

    let test_files = pm.stats.test_files;
    let test_file_ratio = if pm.stats.source_files == 0 { 0.0 } else { ((test_files as f64 / pm.stats.source_files as f64) * 1000.0).round() / 1000.0 };

    let metrics = Metrics {
        files_scanned: pm.stats.files_scanned,
        source_files: pm.stats.source_files,
        modules: pm.stats.modules,
        source_loc: pm.stats.loc,
        test_files,
        test_file_ratio,
        cycles: raw_cycles,
        boundary_violations: boundary_count,
        unresolved_imports: unresolved_count,
        max_file_lines,
        languages: pm.languages.len(),
        secret_suspicions: secret_count,
    };

    let mut dimensions = vec![
        DimensionSummary { id: "correctness".into(), name: "构建与正确性".into(), status: "partial".into(), summary: "Static import resolution only; build, typecheck and tests were not executed in v0.2.0.".into() },
        DimensionSummary { id: "security".into(), name: "安全".into(), status: "partial".into(), summary: "Secret pattern scan only; SAST, SCA vulnerability and license scans are not run in v0.2.0.".into() },
        DimensionSummary { id: "test-strength".into(), name: "测试强度".into(), status: "partial".into(), summary: format!("Test files: {} (ratio {}); coverage and mutation score were not measured.", test_files, test_file_ratio) },
        DimensionSummary { id: "architecture".into(), name: "架构与复杂度".into(), status: "checked".into(), summary: "Language-agnostic: cycles, boundary rules and file size were checked. Complexity is not implemented in v0.2.0.".into() },
        DimensionSummary { id: "dependencies".into(), name: "依赖与供应链".into(), status: "partial".into(), summary: "External imports are classified per language; package graph, existence, CVE and license checks are not run.".into() },
        DimensionSummary { id: "ai-risk".into(), name: "AI 专项".into(), status: "not_run".into(), summary: "Not measured in v0.2.0.".into() },
        DimensionSummary { id: "performance".into(), name: "性能与体验".into(), status: "not_run".into(), summary: "Not measured in v0.2.0.".into() },
        DimensionSummary { id: "delivery".into(), name: "交付与运行".into(), status: "not_run".into(), summary: "Not measured in v0.2.0.".into() },
    ];

    // Reflect the external command checks that actually ran in their dimension summaries.
    for d in dimensions.iter_mut() {
        let related: Vec<&ExecutedCheck> = executed_checks.iter().filter(|c| c.dimension == d.id).collect();
        if related.is_empty() {
            continue;
        }
        let passed = related.iter().filter(|c| c.status == "pass").count();
        let timed_out = related.iter().filter(|c| c.status == "timeout").count();
        let failed = related.len() - passed - timed_out;
        if d.id == "correctness" {
            d.summary = format!(
                "Static import resolution plus {} external command check(s) executed ({} passed, {} failed, {} timed out); coverage and mutation score were not measured.",
                related.len(), passed, failed, timed_out
            );
        } else {
            d.summary.push_str(&format!(
                " External command checks executed: {} ({} passed, {} failed, {} timed out).",
                related.len(), passed, failed, timed_out
            ));
        }
        d.status = if related.iter().any(|c| c.required && c.status != "pass") {
            "fail".to_string()
        } else if related.iter().any(|c| c.status != "pass") {
            "partial".to_string()
        } else {
            "checked".to_string()
        };
    }
    if !options.sarif_files.is_empty() {
        let sarif_blocking = findings.iter().filter(|f| f.rule_id.starts_with("sarif.") && f.blocking).count();
        let sarif_total = findings.iter().filter(|f| f.rule_id.starts_with("sarif.")).count();
        let sarif_advisory = sarif_total - sarif_blocking;
        dimensions.push(DimensionSummary {
            id: "external".into(),
            name: "External tools (SARIF)".into(),
            status: if sarif_blocking > 0 {
                "fail"
            } else if sarif_advisory > 0 {
                "partial"
            } else {
                "checked"
            }
            .into(),
            summary: format!(
                "Imported {} external SARIF result(s) from {} file(s): {} blocking, {} advisory. Results are produced by external tools and are not independently verified by AutoAtlas.",
                sarif_total,
                options.sarif_files.len(),
                sarif_blocking,
                sarif_advisory
            ),
        });
    }

    let mut unknowns = vec![
        "Build, typecheck, unit tests and coverage were not executed (static assessment only).".to_string(),
        "Complexity, exports, package graph, coverage/mutation, SAST/SCA/license/package-existence checks are not implemented in v0.2.0.".to_string(),
        "Runtime dependency, service topology and config layers were not assessed.".to_string(),
        "Language adapters use lightweight static import extraction; dynamic imports / reflection may be missed.".to_string(),
    ];
    if pm.languages.keys().any(|l| l == "TypeScript / JavaScript") {
        unknowns.push("tsconfig path aliases are not resolved in v0.2.0.".to_string());
    }
    if !executed_checks.is_empty() {
        let passed = executed_checks.iter().filter(|c| c.status == "pass").count();
        let timed_out = executed_checks.iter().filter(|c| c.status == "timeout").count();
        let failed = executed_checks.len() - passed - timed_out;
        unknowns[0] = format!(
            "External command checks were executed: {} total ({} passed, {} failed, {} timed out). Coverage, mutation score and any build/typecheck/test steps not configured under `commands` were not measured.",
            executed_checks.len(), passed, failed, timed_out
        );
    } else if !config.commands.is_empty() && !options.run_commands {
        unknowns.push(format!(
            "{} configured external command(s) were not executed (pass --run-commands to run them).",
            config.commands.len()
        ));
    }
    if !options.sarif_files.is_empty() {
        unknowns.push(format!(
            "{} external SARIF result(s) were imported from {} file(s); AutoAtlas records them as reported and does not independently verify or reproduce external-tool results.",
            sarif_findings.len(), options.sarif_files.len()
        ));
    }
    // Under strict verification the missing-evidence reasons must be visible in
    // the passport's "Unknowns / not measured" list. Appended at the end so the
    // legacy unknowns (and their existing order) stay untouched when strict=false.
    if strict && !evidence_complete {
        for reason in &verification_reasons {
            if !unknowns.iter().any(|u| u == reason) {
                unknowns.push(reason.clone());
            }
        }
    }
    let verification = VerificationCoverage {
        strict,
        required_commands,
        executed_required,
        missing_required,
        evidence_complete,
        reasons: verification_reasons,
    };
    let sarif_sources: Vec<String> = options.sarif_files.iter().map(|p| p.to_string_lossy().to_string()).collect();

    Ok(Assessment {
        schema_version: "0.2".into(),
        generated_at,
        repo_name: pm.repo_name.clone(),
        commit: pm.commit.clone(),
        verdict: verdict.to_string(),
        blocking_count,
        advisory_count,
        totals: Totals { findings: findings.len(), new_findings: new_count, existing_findings: existing_count },
        gates,
        dimensions,
        metrics,
        findings,
        executed_checks,
        verification,
        unknowns,
        provenance: Provenance {
            tool: "autoatlas".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            profile: config.profile.clone(),
            baseline_used: baseline.is_some(),
            analysis_generated_at: pm.generated_at.clone(),
            sarif_sources,
        },
    })
}

pub fn render_passport(a: &Assessment) -> String {
    let mut s = String::new();
    s.push_str(&format!("# AutoAtlas Quality Passport — {}\n\n", a.repo_name));
    s.push_str(&format!("**Verdict: {}** · {} blocking · {} advisory · {} baseline\n\n", a.verdict, a.blocking_count, a.advisory_count, a.totals.existing_findings));
    s.push_str(&format!("- generated: {}\n- commit: {}\n- profile: {}\n- baseline used: {}\n\n", a.generated_at, a.commit.clone().unwrap_or_else(|| "n/a".into()), a.provenance.profile, if a.provenance.baseline_used { "yes" } else { "no" }));
    s.push_str("## Gates\n\n| Gate | Mode | Status | Blocking | Advisory |\n|---|---|---|---:|---:|\n");
    for g in &a.gates {
        s.push_str(&format!("| {} | {} | {} | {} | {} |\n", g.id, g.mode, g.status, g.blocking, g.advisory));
    }

    s.push_str("\n## Checks\n\n");
    if a.executed_checks.is_empty() {
        s.push_str("_No external command checks were executed for this assessment._\n\n");
        s.push_str("Configure `commands:` in `.autoatlas/quality.yaml` and pass `--run-commands` to `atlas assess` or `atlas gate` to run them. Commands are never executed by default.\n");
    } else {
        s.push_str("| Check | Command | Status | Exit | Duration (ms) | Required | Dimension |\n|---|---|---|---:|---:|---|---|\n");
        for c in &a.executed_checks {
            let exit = c.exit_code.map(|x| x.to_string()).unwrap_or_else(|| "-".to_string());
            s.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} | {} |\n",
                md_cell(&c.id),
                md_code_cell(&c.command),
                md_cell(&c.status),
                exit,
                c.duration_ms,
                if c.required { "yes" } else { "no" },
                md_cell(&c.dimension)
            ));
        }
        s.push('\n');
        let not_passed: Vec<&ExecutedCheck> = a.executed_checks.iter().filter(|c| c.status != "pass").collect();
        if not_passed.is_empty() {
            s.push_str("All executed command checks passed. Passing-command output tails are kept in `assessment.json` -> `executedChecks[]`.\n");
        } else {
            s.push_str("Output tail for checks that did not pass (also in `assessment.json` -> `executedChecks[]`; older output is dropped when truncated):\n");
            for c in not_passed {
                let exit = c.exit_code.map(|x| x.to_string()).unwrap_or_else(|| "n/a".to_string());
                s.push_str(&format!("\n### Check `{}` - {} (exit {})\n\n", c.id, c.status, exit));
                if c.output_tail.is_empty() {
                    s.push_str("_(no output captured)_\n");
                } else {
                    let fence = fence_for(&c.output_tail);
                    s.push_str(&format!("{}text\n{}\n{}\n", fence, c.output_tail, fence));
                }
            }
        }
    }
    if !a.provenance.sarif_sources.is_empty() {
        let quoted: Vec<String> = a.provenance.sarif_sources.iter().map(|p| format!("`{}`", p)).collect();
        s.push_str(&format!("\nExternal SARIF imported from: {}\n", quoted.join(", ")));
    }
    // Verification coverage is shown for every assessment (legacy and strict),
    // so a reader can always tell whether required-command evidence exists.
    let v = &a.verification;
    let render_ids = |ids: &[String]| -> String {
        if ids.is_empty() {
            "(none)".to_string()
        } else {
            ids.iter().map(|id| format!("`{}`", id.replace('`', "'"))).collect::<Vec<_>>().join(", ")
        }
    };
    s.push_str("\n## Verification\n\n");
    s.push_str(&format!("- strict: {}\n", if v.strict { "true".to_string() } else { "false (legacy)".to_string() }));
    s.push_str(&format!("- requiredCommands: {}\n", render_ids(&v.required_commands)));
    s.push_str(&format!("- executedRequired: {}\n", render_ids(&v.executed_required)));
    s.push_str(&format!("- missingRequired: {}\n", render_ids(&v.missing_required)));
    s.push_str(&format!("- evidenceComplete: {}\n", v.evidence_complete));
    if v.reasons.is_empty() {
        s.push_str("- reasons: (none)\n");
    } else {
        s.push_str("- reasons:\n");
        for r in &v.reasons {
            s.push_str(&format!("  - {}\n", r));
        }
    }
    s.push_str("\n## Metrics\n\n| Metric | Value |\n|---|---|\n");
    s.push_str(&format!("| filesScanned | {} |\n| sourceFiles | {} |\n| modules | {} |\n| sourceLoc | {} |\n| testFiles | {} |\n| testFileRatio | {} |\n| cycles | {} |\n| boundaryViolations | {} |\n| unresolvedImports | {} |\n| maxFileLines | {} |\n| languages | {} |\n| secretSuspicions | {} |\n\n",
        a.metrics.files_scanned, a.metrics.source_files, a.metrics.modules, a.metrics.source_loc, a.metrics.test_files, a.metrics.test_file_ratio, a.metrics.cycles, a.metrics.boundary_violations, a.metrics.unresolved_imports, a.metrics.max_file_lines, a.metrics.languages, a.metrics.secret_suspicions));
    s.push_str("## Blocking findings\n\n");
    let blocking: Vec<&Finding> = a.findings.iter().filter(|f| f.blocking).collect();
    if blocking.is_empty() { s.push_str("_None._\n"); }
    for f in blocking {
        s.push_str(&format!("- **{}** · {} · {}\n  - {}\n", f.rule_id, f.severity, f.title, f.message));
        if let Some(e) = &f.evidence { s.push_str(&format!("  - evidence: `{}`\n", e)); }
        if let Some(r) = &f.remediation { s.push_str(&format!("  - fix: {}\n", r)); }
        s.push_str(&format!("  - id: `{}` · fingerprint: `{}`\n", f.id, f.fingerprint));
    }
    s.push_str("\n## Advisory findings\n\n");
    let advisory: Vec<&Finding> = a.findings.iter().filter(|f| !f.blocking).collect();
    if advisory.is_empty() { s.push_str("_None._\n"); }
    for f in advisory {
        let where_ = match (&f.file, f.line) {
            (Some(p), Some(l)) => format!(" `{}:{}`", p, l),
            (Some(p), None) => format!(" `{}`", p),
            _ => String::new(),
        };
        s.push_str(&format!("- **{}** · {} · {}{} — {}\n", f.rule_id, f.severity, f.freshness, where_, f.message));
    }
    s.push_str("\n## Unknowns / not measured\n\n");
    for u in &a.unknowns { s.push_str(&format!("- {}\n", u)); }
    s.push_str("\n## Dimensions\n\n");
    for d in &a.dimensions { s.push_str(&format!("- **{}** ({}): {}\n", d.name, d.status, d.summary)); }
    let mut assess_cmd = String::from("atlas assess .");
    if !a.executed_checks.is_empty() || (a.verification.strict && !a.verification.required_commands.is_empty()) {
        assess_cmd.push_str(" --run-commands");
    }
    for src in &a.provenance.sarif_sources {
        assess_cmd.push_str(&format!(" --sarif \"{}\"", src.replace('"', "\\\"")));
    }
    s.push_str(&format!("\n## Reproduce\n\n```bash\natlas analyze . && {}\n```\n", assess_cmd));
    s
}

/// Escape a value for a Markdown table cell.
fn md_cell(text: &str) -> String {
    text.replace('|', "\\|").replace(['\r', '\n'], " ")
}

/// Render a command as an inline code span that cannot break the Checks table.
fn md_code_cell(text: &str) -> String {
    let flat = text.replace('|', "\\|").replace(['\r', '\n'], " ");
    if flat.contains('`') {
        format!("`` {} ``", flat)
    } else {
        format!("`{}`", flat)
    }
}

/// Build a backtick fence longer than any backtick run inside `text`.
fn fence_for(text: &str) -> String {
    let mut longest = 0usize;
    let mut run = 0usize;
    for ch in text.chars() {
        if ch == '`' {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    "`".repeat(longest.max(2) + 1)
}

/// SARIF 2.1.0 export of the Quality Passport — consumable by any SARIF-aware CI / IDE.
pub fn assessment_to_sarif(a: &Assessment) -> serde_json::Value {
    let mut rule_ids: Vec<&str> = a.findings.iter().map(|f| f.rule_id.as_str()).collect();
    rule_ids.sort();
    rule_ids.dedup();
    let rules: Vec<serde_json::Value> = rule_ids
        .iter()
        .map(|id| serde_json::json!({"id": id, "shortDescription": {"text": id}}))
        .collect();
    let results: Vec<serde_json::Value> = a
        .findings
        .iter()
        .map(|f| {
            let mut locations: Vec<serde_json::Value> = Vec::new();
            if let Some(file) = &f.file {
                let mut phys = serde_json::json!({"artifactLocation": {"uri": file}});
                if let Some(line) = f.line {
                    phys["region"] = serde_json::json!({"startLine": line});
                }
                locations.push(serde_json::json!({"physicalLocation": phys}));
            }
            let level = if f.blocking {
                "error"
            } else if f.severity == "critical" || f.severity == "high" {
                "warning"
            } else {
                "note"
            };
            let mut props = serde_json::json!({
                "blocking": f.blocking,
                "freshness": f.freshness,
                "severity": f.severity
            });
            if let Some(e) = &f.evidence {
                props["evidence"] = serde_json::json!(e);
            }
            if let Some(r) = &f.remediation {
                props["remediation"] = serde_json::json!(r);
            }
            serde_json::json!({
                "ruleId": f.rule_id,
                "level": level,
                "message": {"text": f.message},
                "locations": locations,
                "partialFingerprints": {"autoatlas/v1": f.fingerprint},
                "properties": props
            })
        })
        .collect();
    serde_json::json!({
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "version": "2.1.0",
        "runs": [{
            "tool": {"driver": {"name": "AutoAtlas", "version": env!("CARGO_PKG_VERSION"), "rules": rules}},
            "results": results
        }]
    })
}

pub fn write_assessment_artifacts(root: &Path, a: &Assessment) -> Result<()> {
    let dir = root.join(AUTODIR);
    fs::create_dir_all(&dir)?;
    fs::write(dir.join("assessment.json"), serde_json::to_string_pretty(a)? + "\n")?;
    fs::write(dir.join("assessment.sarif"), serde_json::to_string_pretty(&assessment_to_sarif(a))? + "\n")?;
    fs::write(dir.join("passport.md"), render_passport(a))?;
    Ok(())
}
