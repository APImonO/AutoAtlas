//! Persistent structure policy (`.autoatlas/structure-policy.yaml`).
//!
//! Atlas Studio's policy-class operations (`forbidEdge` / `allowEdge` / `lockContract`) are
//! persisted here by [`apply_studio_ops`] and merged into [`crate::config::Config`] by
//! `load_config`, so `atlas assess` / `atlas gate` enforce exactly what the canvas declared.
//!
//! Three rule families:
//! * `forbidEdges`  – module A may not import module B (Internal resolved edges only).
//! * `allowEdges`   – module-pair exceptions. They exempt BOTH glob `boundaries` and
//!                    `forbidEdges` for the same `(from, to)` module pair.
//! * `lockedContracts` – content-hash locks over every file of a module (`sha256`). This is a
//!                    file-content lock, not an API-signature lock.
//!
//! `moveFile` / `renameModule` / `extractModule` are not policy operations and are ignored here
//! (they still become structure tasks in `compile_structure`).

use crate::config::Config;
use crate::model::ProjectMap;
use crate::structure::StudioOp;
use crate::util::{atomic_write, now_iso, sha256_hex};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Repository-relative location of the persisted structure policy.
pub const POLICY_REL: &str = ".autoatlas/structure-policy.yaml";
/// Schema version written for fresh policy files and used when the field is missing.
pub const POLICY_SCHEMA_VERSION: &str = "0.2";

/// `forbidEdges[]`: module `from` must not depend on module `to`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct ForbiddenEdgeRule {
    /// Stable rule id, e.g. `forbid:<from>-><to>`. Used in finding fingerprints/messages.
    pub id: String,
    pub from: String,
    pub to: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// `allowEdges[]`: exception for the module pair (`from`, `to`).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct AllowedEdgeRule {
    pub from: String,
    pub to: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// `lockedContracts[]`: content-hash lock for all files of `module`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct LockedContractRule {
    pub module: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// repo-relative POSIX path -> lower-case hex sha256 of the file bytes at lock time.
    pub files: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locked_at: Option<String>,
}

/// Whole `.autoatlas/structure-policy.yaml` document.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct StructurePolicy {
    pub schema_version: String,
    pub forbid_edges: Vec<ForbiddenEdgeRule>,
    pub allow_edges: Vec<AllowedEdgeRule>,
    pub locked_contracts: Vec<LockedContractRule>,
}

impl Default for StructurePolicy {
    fn default() -> Self {
        Self {
            schema_version: POLICY_SCHEMA_VERSION.to_string(),
            forbid_edges: Vec::new(),
            allow_edges: Vec::new(),
            locked_contracts: Vec::new(),
        }
    }
}

/// One entry of `PolicyApplyReport::lockedContracts` (names + file counts, JSON friendly).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LockedContractSummary {
    pub module: String,
    pub files: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locked_at: Option<String>,
}

/// Result of [`apply_studio_ops`]; also returned as `"policy"` by Studio `compile_value`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PolicyApplyReport {
    /// True only when the persisted rule set changed and the policy file was (re)written.
    pub changed: bool,
    /// Resulting forbid rules, sorted by `(from, to)`.
    pub forbid_edges: Vec<ForbiddenEdgeRule>,
    /// Resulting allow rules, sorted by `(from, to)`.
    pub allow_edges: Vec<AllowedEdgeRule>,
    /// Resulting locks, sorted by module (names + file counts).
    pub locked_contracts: Vec<LockedContractSummary>,
    /// Non-fatal issues (unknown module, self-loop, no files, unreadable file, ...).
    pub warnings: Vec<String>,
    /// Always [`POLICY_REL`].
    pub policy_file: String,
}

/// Normalize a module reference coming from the canvas or from YAML:
/// strip a leading `mod:` and any leading/trailing `/` (and surrounding whitespace).
pub fn normalize_module_ref(value: &str) -> String {
    let mut s = value.trim();
    loop {
        let next = s.trim_matches('/');
        let next = next.strip_prefix("mod:").unwrap_or(next);
        if next == s {
            return s.to_string();
        }
        s = next;
    }
}

fn sort_forbid(rules: &mut Vec<ForbiddenEdgeRule>) {
    rules.sort_by(|a, b| a.from.cmp(&b.from).then(a.to.cmp(&b.to)).then(a.id.cmp(&b.id)));
}

fn sort_allow(rules: &mut Vec<AllowedEdgeRule>) {
    rules.sort_by(|a, b| a.from.cmp(&b.from).then(a.to.cmp(&b.to)));
}

fn sort_locks(rules: &mut Vec<LockedContractRule>) {
    rules.sort_by(|a, b| a.module.cmp(&b.module));
}

fn canonical_module(value: &str) -> String {
    normalize_module_ref(value)
}

fn canonical_forbid_id(rule: &ForbiddenEdgeRule) -> String {
    if rule.id.trim().is_empty() {
        format!("forbid:{}->{}", canonical_module(&rule.from), canonical_module(&rule.to))
    } else {
        rule.id.clone()
    }
}

/// Normalize module references and produce a deterministic, duplicate-free view of the policy.
/// This is what `save_policy` writes and what `apply_studio_ops` compares against.
pub fn canonicalize_policy(mut policy: StructurePolicy) -> StructurePolicy {
    if policy.schema_version.trim().is_empty() {
        policy.schema_version = POLICY_SCHEMA_VERSION.to_string();
    }
    for rule in &mut policy.forbid_edges {
        rule.from = canonical_module(&rule.from);
        rule.to = canonical_module(&rule.to);
        rule.id = canonical_forbid_id(rule);
    }
    for rule in &mut policy.allow_edges {
        rule.from = canonical_module(&rule.from);
        rule.to = canonical_module(&rule.to);
    }
    for rule in &mut policy.locked_contracts {
        rule.module = canonical_module(&rule.module);
    }
    sort_forbid(&mut policy.forbid_edges);
    policy.forbid_edges.dedup_by(|a, b| a.from == b.from && a.to == b.to);
    sort_allow(&mut policy.allow_edges);
    policy.allow_edges.dedup_by(|a, b| a.from == b.from && a.to == b.to);
    sort_locks(&mut policy.locked_contracts);
    policy.locked_contracts.dedup_by(|a, b| a.module == b.module);
    policy
}

/// Read `.autoatlas/structure-policy.yaml`. A missing file (or a whitespace-only file) is an
/// empty policy; a malformed YAML file is an error so broken rules are never silently ignored.
pub fn load_policy(root: &Path) -> Result<StructurePolicy> {
    let path = root.join(POLICY_REL);
    if !path.exists() {
        return Ok(StructurePolicy::default());
    }
    let text = fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
    if text.trim().is_empty() {
        return Ok(StructurePolicy::default());
    }
    let policy: StructurePolicy =
        serde_yaml::from_str(&text).with_context(|| format!("parse {}", POLICY_REL))?;
    Ok(canonicalize_policy(policy))
}

/// Persist the policy: deterministic order (forbid/allow by `from`,`to`; locks by `module`),
/// pretty YAML, atomic write (sibling temp file + rename). Returns the written path.
pub fn save_policy(root: &Path, policy: &StructurePolicy) -> Result<PathBuf> {
    let sorted = canonicalize_policy(policy.clone());
    let text = serde_yaml::to_string(&sorted).context("serialize structure policy")?;
    let path = root.join(POLICY_REL);
    atomic_write(&path, text.as_bytes())
        .with_context(|| format!("write {}", path.display()))?;
    Ok(path)
}

/// Apply Studio ops (in order) to the persisted policy. Only policy-class ops take effect here:
/// `forbidEdge`, `allowEdge`, `lockContract`; `moveFile` / `renameModule` / `extractModule` are
/// ignored (they belong to `compile_structure`).
///
/// * `forbidEdge { from, to, note }` – upsert the forbid rule for the module pair (stable id
///   `forbid:<from>-><to>`; a supplied note replaces the old note, `None` keeps an old note) and
///   drop any allow rule for the same pair. A rule is recorded even when no such dependency exists
///   today. Self-loops and unknown modules are skipped with a warning.
/// * `allowEdge { from, to }` – upsert the allow rule for the pair and drop any forbid rule for it.
///   Self-loops and unknown modules are skipped with a warning.
/// * `lockContract { module, note }` – read every file of the module from `root`, record
///   `path -> sha256`, and set `lockedAt`. An identical existing lock is left untouched
///   (idempotent: no write, `lockedAt` does not move). Changed hashes refresh `files` and
///   `lockedAt`; `note` is only replaced when the op supplies one. A module without files, or a
///   module where any file cannot be read, is skipped with a warning and leaves an existing lock
///   untouched.
///
/// The file is written only when the canonical result differs from the canonical input, so
/// repeating the same ops is a byte-for-byte no-op.
pub fn apply_studio_ops(
    root: &Path,
    project: &ProjectMap,
    ops: &[StudioOp],
) -> Result<PolicyApplyReport> {
    let mut policy = load_policy(root)?;
    let before = policy.clone();
    let mut warnings: Vec<String> = Vec::new();

    let known_modules: BTreeSet<String> = project
        .modules
        .iter()
        .map(|m| normalize_module_ref(&m.path))
        .collect();

    for op in ops {
        match op {
            StudioOp::ForbidEdge { from, to, note } => {
                let from = normalize_module_ref(from);
                let to = normalize_module_ref(to);
                if from == to {
                    warnings.push(format!(
                        "forbidEdge {} → {}: self-loop ignored (a module cannot forbid itself)",
                        from, to
                    ));
                    continue;
                }
                if !known_modules.contains(&from) || !known_modules.contains(&to) {
                    warnings.push(format!(
                        "forbidEdge {} → {}: unknown module reference; skipped",
                        from, to
                    ));
                    continue;
                }
                // An explicit forbid supersedes an earlier allow for the same pair.
                policy.allow_edges.retain(|a| !(a.from == from && a.to == to));
                if let Some(existing) = policy.forbid_edges.iter_mut().find(|r| r.from == from && r.to == to) {
                    if note.is_some() {
                        existing.note = note.clone();
                    }
                } else {
                    policy.forbid_edges.push(ForbiddenEdgeRule {
                        id: format!("forbid:{}->{}", from, to),
                        from,
                        to,
                        note: note.clone(),
                    });
                }
            }
            StudioOp::AllowEdge { from, to } => {
                let from = normalize_module_ref(from);
                let to = normalize_module_ref(to);
                if from == to {
                    warnings.push(format!(
                        "allowEdge {} → {}: self-loop ignored (an allow exception needs two modules)",
                        from, to
                    ));
                    continue;
                }
                if !known_modules.contains(&from) || !known_modules.contains(&to) {
                    warnings.push(format!(
                        "allowEdge {} → {}: unknown module reference; skipped",
                        from, to
                    ));
                    continue;
                }
                // An explicit allow (exception) supersedes an earlier forbid for the same pair.
                policy.forbid_edges.retain(|r| !(r.from == from && r.to == to));
                if !policy.allow_edges.iter().any(|a| a.from == from && a.to == to) {
                    policy.allow_edges.push(AllowedEdgeRule { from, to, note: None });
                }
            }
            StudioOp::LockContract { module, note } => {
                let module = normalize_module_ref(module);
                if !known_modules.contains(&module) {
                    warnings.push(format!(
                        "lockContract {}: unknown module reference; skipped",
                        module
                    ));
                    continue;
                }
                let mut files: BTreeMap<String, String> = BTreeMap::new();
                let mut read_error: Option<String> = None;
                for f in project.files.iter().filter(|f| normalize_module_ref(&f.module) == module) {
                    match fs::read(root.join(&f.path)) {
                        Ok(bytes) => {
                            files.insert(f.path.clone(), sha256_hex(&bytes));
                        }
                        Err(e) => {
                            read_error = Some(format!(
                                "lockContract {}: cannot read {}: {}; lock not updated",
                                module, f.path, e
                            ));
                            break;
                        }
                    }
                }
                if let Some(w) = read_error {
                    warnings.push(w);
                    continue;
                }
                if files.is_empty() {
                    warnings.push(format!(
                        "lockContract {}: no files found for module; skipped",
                        module
                    ));
                    continue;
                }
                if let Some(existing) = policy.locked_contracts.iter_mut().find(|l| l.module == module) {
                    if note.is_some() {
                        existing.note = note.clone();
                    }
                    if existing.files != files {
                        existing.files = files;
                        existing.locked_at = Some(now_iso());
                    } else if existing.locked_at.is_none() {
                        existing.locked_at = Some(now_iso());
                    }
                } else {
                    policy.locked_contracts.push(LockedContractRule {
                        module,
                        note: note.clone(),
                        files,
                        locked_at: Some(now_iso()),
                    });
                }
            }
            // Not policy operations: they are compiled into structure tasks, not persisted here.
            StudioOp::MoveFile { .. }
            | StudioOp::RenameModule { .. }
            | StudioOp::ExtractModule { .. } => {}
        }
    }

    let policy = canonicalize_policy(policy);
    let changed = policy != before;
    if changed {
        save_policy(root, &policy)?;
    }

    let locked_contracts = policy
        .locked_contracts
        .iter()
        .map(|l| LockedContractSummary {
            module: l.module.clone(),
            files: l.files.len(),
            locked_at: l.locked_at.clone(),
        })
        .collect();

    Ok(PolicyApplyReport {
        changed,
        forbid_edges: policy.forbid_edges,
        allow_edges: policy.allow_edges,
        locked_contracts,
        warnings,
        policy_file: POLICY_REL.to_string(),
    })
}

/// Merge a loaded structure policy into a config's `architecture` rules (called by `load_config`).
///
/// * `quality.yaml` rules stay in place; policy forbid/allow rules are appended unless the same
///   `(from, to)` module pair is already present (the earlier `quality.yaml` rule wins).
/// * For locks, a policy lock **replaces** a `quality.yaml` lock for the same module (the policy
///   file is refreshed by Studio, so its hashes are authoritative); other locks are appended.
/// * `from`/`to`/`module` references are normalized (`mod:` prefix and `/` trimmed) and every list
///   ends up sorted for deterministic config output.
pub fn merge_policy_into_config(cfg: &mut Config, policy: &StructurePolicy) {
    let arch = &mut cfg.architecture;

    let mut forbid: Vec<ForbiddenEdgeRule> = Vec::new();
    for rule in arch.forbid_edges.drain(..).chain(policy.forbid_edges.iter().cloned()) {
        let mut r = rule;
        r.from = normalize_module_ref(&r.from);
        r.to = normalize_module_ref(&r.to);
        r.id = canonical_forbid_id(&r);
        if forbid.iter().any(|e| e.from == r.from && e.to == r.to) {
            continue;
        }
        forbid.push(r);
    }
    sort_forbid(&mut forbid);
    arch.forbid_edges = forbid;

    let mut allow: Vec<AllowedEdgeRule> = Vec::new();
    for rule in arch.allow_edges.drain(..).chain(policy.allow_edges.iter().cloned()) {
        let mut r = rule;
        r.from = normalize_module_ref(&r.from);
        r.to = normalize_module_ref(&r.to);
        if allow.iter().any(|e| e.from == r.from && e.to == r.to) {
            continue;
        }
        allow.push(r);
    }
    sort_allow(&mut allow);
    arch.allow_edges = allow;

    let mut locks: Vec<LockedContractRule> = Vec::new();
    for rule in arch.locked_contracts.drain(..) {
        let mut r = rule;
        r.module = normalize_module_ref(&r.module);
        if let Some(pos) = locks.iter().position(|l| l.module == r.module) {
            locks[pos] = r;
        } else {
            locks.push(r);
        }
    }
    for rule in policy.locked_contracts.iter().cloned() {
        let mut r = rule;
        r.module = normalize_module_ref(&r.module);
        if let Some(pos) = locks.iter().position(|l| l.module == r.module) {
            locks[pos] = r;
        } else {
            locks.push(r);
        }
    }
    sort_locks(&mut locks);
    arch.locked_contracts = locks;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_strips_mod_prefix_and_slashes() {
        assert_eq!(normalize_module_ref("mod:ts/billing"), "ts/billing");
        assert_eq!(normalize_module_ref("/ts/billing/"), "ts/billing");
        assert_eq!(normalize_module_ref("  /mod:ts/billing/ "), "ts/billing");
        assert_eq!(normalize_module_ref("mod:/ts/billing/"), "ts/billing");
    }
}
