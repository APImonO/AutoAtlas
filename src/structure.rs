//! Atlas Studio: compile simple graphical structure operations (ArchOps) into
//! deterministic tasks and prompts. Language-agnostic: works on ProjectMap only.

use crate::config::Config;
use crate::model::{ImportKind, ProjectMap, SourceFile};
use crate::util::sha256_hex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "type")]
pub enum StudioOp {
    #[serde(rename = "forbidEdge", rename_all = "camelCase")]
    ForbidEdge {
        from: String,
        to: String,
        #[serde(default)]
        note: Option<String>,
    },
    #[serde(rename = "allowEdge", rename_all = "camelCase")]
    AllowEdge { from: String, to: String },
    #[serde(rename = "moveFile", rename_all = "camelCase")]
    MoveFile { file: String, to_module: String },
    #[serde(rename = "renameModule")]
    RenameModule { from: String, to: String },
    #[serde(rename = "extractModule", rename_all = "camelCase")]
    ExtractModule { module: String, files: Vec<String> },
    #[serde(rename = "lockContract", rename_all = "camelCase")]
    LockContract {
        module: String,
        #[serde(default)]
        note: Option<String>,
    },
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct StructureTask {
    pub id: String,
    pub title: String,
    pub goal: String,
    pub scope: Vec<String>,
    pub depends_on: Vec<String>,
    pub kind: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct StructurePlan {
    pub schema_version: String,
    pub ops: Vec<StudioOp>,
    pub tasks: Vec<StructureTask>,
    pub warnings: Vec<String>,
    pub summary: String,
    /// Deterministic SHA-256 (lower-case hex) of the compiled plan content; see `compute_plan_hash`.
    /// `#[serde(default)]` keeps plans written before S2-05 deserializable (empty string).
    #[serde(default)]
    pub plan_hash: String,
    /// Commit the plan was compiled against (`git rev-parse HEAD` on the Studio path; the analyzed
    /// commit for bare `compile_structure`). Omitted from JSON when unknown / no git.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_commit: Option<String>,
}

/// Domain tag mixed into every plan hash so the digest cannot be confused with another SHA-256 use.
const PLAN_HASH_DOMAIN: &[u8] = b"autoatlas.structure-plan/v1\n";

/// Canonical hash material. Field order (and therefore serialized key order) is fixed:
/// schemaVersion, ops, tasks, warnings, summary, baseCommit. Nothing time- or path-dependent
/// enters this struct.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PlanHashMaterial<'a> {
    schema_version: &'a str,
    ops: &'a [StudioOp],
    tasks: &'a [StructureTask],
    warnings: &'a [String],
    summary: &'a str,
    base_commit: Option<&'a str>,
}

/// Deterministic SHA-256 (lower-case hex) of the semantic content of a compiled plan.
///
/// `sha256(PLAN_HASH_DOMAIN || serde_json::to_vec({schemaVersion, ops, tasks, warnings, summary,
/// baseCommit}))` where the JSON is compact UTF-8. `baseCommit: null` is serialized explicitly when
/// unknown, so "no git" is part of the material too. Wall-clock time, absolute paths and prompt
/// text (which carries a generation timestamp) are deliberately excluded.
pub fn compute_plan_hash(
    schema_version: &str,
    ops: &[StudioOp],
    tasks: &[StructureTask],
    warnings: &[String],
    summary: &str,
    base_commit: Option<&str>,
) -> String {
    let material = PlanHashMaterial { schema_version, ops, tasks, warnings, summary, base_commit };
    let json = serde_json::to_vec(&material).expect("plan hash material is always serializable");
    let mut bytes = Vec::with_capacity(PLAN_HASH_DOMAIN.len() + json.len());
    bytes.extend_from_slice(PLAN_HASH_DOMAIN);
    bytes.extend_from_slice(&json);
    sha256_hex(&bytes)
}

impl StructurePlan {
    /// Recompute the hash from this plan's content fields (the stored `plan_hash` is ignored).
    pub fn content_hash(&self) -> String {
        compute_plan_hash(
            &self.schema_version,
            &self.ops,
            &self.tasks,
            &self.warnings,
            &self.summary,
            self.base_commit.as_deref(),
        )
    }

    /// True when `plan_hash` is non-empty and matches the content fields.
    pub fn hash_is_valid(&self) -> bool {
        !self.plan_hash.is_empty() && self.plan_hash == self.content_hash()
    }
}

/// Full commit id (`git rev-parse HEAD`) of the work tree containing `root`, when git is usable.
/// Returns `None` when git is missing, `root` is not inside a git work tree, or the command fails.
/// No repository or global git configuration is modified.
pub fn git_base_commit(root: &Path) -> Option<String> {
    let out = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(root)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8(out.stdout).ok()?.trim().to_string();
    if s.is_empty() || !s.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(s.to_ascii_lowercase())
}

fn norm_module(s: &str) -> String {
    let s = s.strip_prefix("mod:").unwrap_or(s);
    s.trim_matches('/').to_string()
}

fn module_files<'a>(project: &'a ProjectMap, module: &str) -> Vec<&'a SourceFile> {
    project.files.iter().filter(|f| f.module == module).collect()
}

struct Draft {
    bucket: u8,
    sort_key: String,
    task: StructureTask,
}

/// Compile graphical structure ops into a deterministic plan.
///
/// `baseCommit` is the commit recorded by analysis in `ProjectMap.commit` (a short `HEAD` when
/// `analyze` could run git). Callers that know the repository root should use
/// [`compile_structure_at`] instead, which binds the full `git rev-parse HEAD`.
pub fn compile_structure(project: &ProjectMap, config: &Config, ops: &[StudioOp]) -> StructurePlan {
    compile_structure_with_base(project, config, ops, project.commit.clone())
}

/// Compile and bind `baseCommit` to the full `git rev-parse HEAD` at `root` when git is available.
/// Falls back to the commit recorded in the project map (and then to `None`). Studio's
/// `compile_value` uses this entry point.
pub fn compile_structure_at(
    project: &ProjectMap,
    config: &Config,
    ops: &[StudioOp],
    root: &Path,
) -> StructurePlan {
    let base = git_base_commit(root).or_else(|| project.commit.clone());
    compile_structure_with_base(project, config, ops, base)
}

/// Compile with an explicit `base_commit` (tests / callers that resolve the repository state
/// themselves). `planHash` is always computed here from the finished content.
pub fn compile_structure_with_base(
    project: &ProjectMap,
    _config: &Config,
    ops: &[StudioOp],
    base_commit: Option<String>,
) -> StructurePlan {
    let mut warnings: Vec<String> = Vec::new();
    let mut drafts: Vec<Draft> = Vec::new();
    let module_paths: BTreeSet<String> = project.modules.iter().map(|m| m.path.clone()).collect();
    let file_to_module: BTreeMap<&str, &str> =
        project.files.iter().map(|f| (f.path.as_str(), f.module.as_str())).collect();
    let file_exists = |p: &str| project.files.iter().any(|f| f.path == p);

    for op in ops {
        match op {
            StudioOp::ForbidEdge { from, to, note } => {
                let (from, to) = (norm_module(from), norm_module(to));
                if !module_paths.contains(&from) || !module_paths.contains(&to) {
                    warnings.push(format!("forbidEdge {} → {}: unknown module reference", from, to));
                    continue;
                }
                let mut scope: BTreeSet<String> = BTreeSet::new();
                let mut count = 0usize;
                for f in &project.files {
                    if f.module != from {
                        continue;
                    }
                    for imp in &f.imports {
                        if imp.kind != ImportKind::Internal {
                            continue;
                        }
                        if let Some(resolved) = &imp.resolved {
                            if file_to_module.get(resolved.as_str()).copied() == Some(to.as_str()) {
                                count += 1;
                                scope.insert(f.path.clone());
                                scope.insert(resolved.clone());
                            }
                        }
                    }
                }
                if count == 0 {
                    warnings.push(format!(
                        "forbidEdge {} → {}: no existing dependency found; rule recorded only.",
                        from, to
                    ));
                    continue;
                }
                let title = format!("Remove forbidden dependency: {} → {}", from, to);
                let goal = format!(
                    "Remove every forbidden dependency from module \"{}\" to module \"{}\" ({} violating import(s)). Replace them with an allowed public API or interface, preserve existing behavior, and do not add new dependencies.{}",
                    from,
                    to,
                    count,
                    note.as_ref().map(|n| format!(" Note: {}", n)).unwrap_or_default()
                );
                drafts.push(Draft {
                    bucket: 3,
                    sort_key: title.clone(),
                    task: StructureTask {
                        id: String::new(),
                        title,
                        goal,
                        scope: scope.into_iter().collect(),
                        depends_on: vec![],
                        kind: "boundary".into(),
                    },
                });
            }
            StudioOp::AllowEdge { from, to } => {
                let (from, to) = (norm_module(from), norm_module(to));
                if !module_paths.contains(&from) || !module_paths.contains(&to) {
                    warnings.push(format!("allowEdge {} → {}: unknown module reference", from, to));
                } else {
                    warnings.push(format!(
                        "Policy note: allowed dependency {} → {} (no code change generated).",
                        from, to
                    ));
                }
            }
            StudioOp::MoveFile { file, to_module } => {
                let target = norm_module(to_module);
                let src = match project.files.iter().find(|f| &f.path == file) {
                    Some(f) => f,
                    None => {
                        warnings.push(format!("moveFile: file not found: {}", file));
                        continue;
                    }
                };
                if src.module == target {
                    warnings.push(format!("moveFile: {} is already in module {}", file, target));
                    continue;
                }
                let title = format!("Move {} to module {}", file, target);
                let goal = format!(
                    "Move file \"{}\" from module \"{}\" into module \"{}\". Update all internal imports, re-exports and tests so existing behavior is unchanged; do not add new dependencies.",
                    file, src.module, target
                );
                drafts.push(Draft {
                    bucket: 2,
                    sort_key: title.clone(),
                    task: StructureTask {
                        id: String::new(),
                        title,
                        goal,
                        scope: vec![file.clone()],
                        depends_on: vec![],
                        kind: "refactor".into(),
                    },
                });
            }
            StudioOp::RenameModule { from, to } => {
                let (from, to) = (norm_module(from), norm_module(to));
                let files = module_files(project, &from);
                if files.is_empty() {
                    warnings.push(format!("renameModule: module not found or empty: {}", from));
                    continue;
                }
                if from == to {
                    warnings.push(format!("renameModule: source and target are identical ({})", from));
                    continue;
                }
                let scope: Vec<String> = files.iter().map(|f| f.path.clone()).collect();
                let title = format!("Rename module {} → {}", from, to);
                let goal = format!(
                    "Rename module \"{}\" to \"{}\". Move its files, update every import / export / path reference and keep the public behavior unchanged; do not add new dependencies.",
                    from, to
                );
                drafts.push(Draft {
                    bucket: 1,
                    sort_key: title.clone(),
                    task: StructureTask {
                        id: String::new(),
                        title,
                        goal,
                        scope,
                        depends_on: vec![],
                        kind: "refactor".into(),
                    },
                });
            }
            StudioOp::ExtractModule { module, files } => {
                let target = norm_module(module);
                let mut scope: BTreeSet<String> = BTreeSet::new();
                for f in files {
                    if file_exists(f) {
                        scope.insert(f.clone());
                    } else {
                        warnings.push(format!("extractModule: file not found: {}", f));
                    }
                }
                if scope.is_empty() {
                    warnings.push(format!("extractModule {}: no valid files", target));
                    continue;
                }
                let scope_vec: Vec<String> = scope.into_iter().collect();
                let title = format!("Extract module {} from {} file(s)", target, scope_vec.len());
                let goal = format!(
                    "Extract the listed files into a new module \"{}\". Define its public surface (interfaces / exports), update consumers' imports, and preserve the existing behavior.",
                    target
                );
                drafts.push(Draft {
                    bucket: 0,
                    sort_key: title.clone(),
                    task: StructureTask {
                        id: String::new(),
                        title,
                        goal,
                        scope: scope_vec,
                        depends_on: vec![],
                        kind: "structure".into(),
                    },
                });
            }
            StudioOp::LockContract { module, note } => {
                let module = norm_module(module);
                if !module_paths.contains(&module) {
                    warnings.push(format!("lockContract: unknown module {}", module));
                } else {
                    warnings.push(format!(
                        "LOCKED contract \"{}\": keep its public API stable (no code task generated).{}",
                        module,
                        note.as_ref().map(|n| format!(" Note: {}", n)).unwrap_or_default()
                    ));
                }
            }
        }
    }

    drafts.sort_by(|a, b| a.bucket.cmp(&b.bucket).then(a.sort_key.cmp(&b.sort_key)));

    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut tasks: Vec<StructureTask> = Vec::new();
    for mut d in drafts {
        if !seen.insert(d.sort_key.clone()) {
            continue;
        }
        d.task.id = format!("T{:02}", tasks.len() + 1);
        tasks.push(d.task);
    }

    // Lightweight DAG, by canonical task order (bucket, then title — not input op order):
    // a later task depends on EVERY earlier task that shares at least one scope file.
    // No other (module-level, op-order) edges are inferred. BTreeSet makes `dependsOn`
    // explicitly sorted and deduplicated; ids are issued in ascending order so the
    // dependency ids also read in creation order.
    for i in 0..tasks.len() {
        let scope_i: BTreeSet<&str> = tasks[i].scope.iter().map(String::as_str).collect();
        let deps: BTreeSet<String> = tasks[..i]
            .iter()
            .filter(|earlier| earlier.scope.iter().any(|s| scope_i.contains(s.as_str())))
            .map(|earlier| earlier.id.clone())
            .collect();
        tasks[i].depends_on = deps.into_iter().collect();
    }

    warnings.sort();
    warnings.dedup();
    let summary = format!("{} task(s) from {} op(s), {} warning(s)", tasks.len(), ops.len(), warnings.len());

    let mut plan = StructurePlan {
        schema_version: "0.2".into(),
        ops: ops.to_vec(),
        tasks,
        warnings,
        summary,
        plan_hash: String::new(),
        base_commit,
    };
    plan.plan_hash = plan.content_hash();
    plan
}
