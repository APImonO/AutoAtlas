//! Human review annotations for evidence-chain nodes (B4).
//!
//! Reviews are stored separately from gate artifacts in `.autoatlas/reviews.json`.
//! They are **human input only**: setting a review never changes the verdict,
//! findings, assessment artifacts, run.json or any gate logic. The evidence
//! projection merges them onto the matching `NodeAudit.review` field for the UI.
//!
//! File shape (schemaVersion `"1"`, camelCase):
//! ```json
//! {"schemaVersion":"1","reviews":{"mod:ts/billing":{"state":"approved","note":"looks good","at":"2026-..."}}}
//! ```
//! Allowed states: `approved`, `rejected`, `needs_work`. Setting `unreviewed`
//! removes the entry (the node's `review` is then omitted/null).

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::util::{atomic_write, now_iso};

pub const REVIEWS_REL: &str = ".autoatlas/reviews.json";
pub const REVIEWS_SCHEMA_VERSION: &str = "1";
pub const MAX_NOTE_CHARS: usize = 4000;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HumanReview {
    /// `approved` | `rejected` | `needs_work`
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// ISO-8601 timestamp written when the review was recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct ReviewFile {
    #[serde(default)]
    schema_version: Option<String>,
    #[serde(default)]
    reviews: BTreeMap<String, HumanReview>,
}

/// Whether `state` is a stored review state (`unreviewed` is an action, not stored).
pub fn is_valid_stored_state(state: &str) -> bool {
    matches!(state, "approved" | "rejected" | "needs_work")
}

/// Whether `state` is accepted by [`set_review`] (includes `unreviewed` = clear).
pub fn is_valid_action_state(state: &str) -> bool {
    state == "unreviewed" || is_valid_stored_state(state)
}

fn validate_store(map: &BTreeMap<String, HumanReview>) -> Result<()> {
    for (id, r) in map {
        if id.trim().is_empty() {
            bail!("reviews file contains an empty node id");
        }
        if !is_valid_stored_state(r.state.as_str()) {
            bail!("reviews file contains an invalid state for {}: {:?}", id, r.state);
        }
        if let Some(note) = &r.note {
            if note.chars().count() > MAX_NOTE_CHARS {
                bail!("reviews file note for {} is too long (max {} chars)", id, MAX_NOTE_CHARS);
            }
        }
    }
    Ok(())
}

/// Load human reviews from `.autoatlas/reviews.json`. Missing file -> empty map.
/// Invalid JSON / unexpected state / too-long note -> error (callers decide whether
/// to surface that as an error or as an evidence gap).
pub fn load_reviews(root: &Path) -> Result<BTreeMap<String, HumanReview>> {
    let path = root.join(REVIEWS_REL);
    if !path.exists() {
        return Ok(BTreeMap::new());
    }
    let text = fs::read_to_string(&path)
        .with_context(|| format!("read {}", path.display()))?;
    let file: ReviewFile = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .with_context(|| format!("parse {} (expected reviews.json schema v1)", path.display()))?;
    if let Some(v) = &file.schema_version {
        if v != REVIEWS_SCHEMA_VERSION {
            bail!("unsupported reviews.json schemaVersion {:?} (expected {:?})", v, REVIEWS_SCHEMA_VERSION);
        }
    }
    validate_store(&file.reviews)?;
    Ok(file.reviews)
}

/// Record or clear a human review for one evidence node.
///
/// * Validates `state` (`approved` | `rejected` | `needs_work` | `unreviewed`).
/// * Verifies `node_id` exists in the current **audit** evidence bundle (module /
///   finding / root) so typos cannot create orphan annotations.
/// * `unreviewed` removes the entry (and returns `review: null`).
/// * Writes `.autoatlas/reviews.json` atomically; never touches assessment/verdict.
pub fn set_review(root: &Path, node_id: &str, state: &str, note: Option<&str>) -> Result<Value> {
    let node_id = node_id.trim();
    if node_id.is_empty() {
        bail!("nodeId is required");
    }
    let state = state.trim();
    if !is_valid_action_state(state) {
        bail!("invalid review state {:?}; expected approved, rejected, needs_work or unreviewed", state);
    }
    // Validate against the read-only audit projection (not run-scoped nodes).
    let bundle = crate::evidence::build_evidence(root, None)
        .context("cannot validate review target: evidence projection failed")?;
    if !bundle.nodes.iter().any(|n| n.id == node_id) {
        bail!("unknown evidence node id: {}", node_id);
    }
    let note = note.map(str::trim).filter(|s| !s.is_empty()).map(|s| s.to_string());
    if let Some(n) = &note {
        if n.chars().count() > MAX_NOTE_CHARS {
            bail!("note is too long (max {} characters)", MAX_NOTE_CHARS);
        }
    }
    let mut reviews = load_reviews(root)?;
    let review_value: Value;
    if state == "unreviewed" {
        reviews.remove(node_id);
        review_value = Value::Null;
    } else {
        let r = HumanReview {
            state: state.to_string(),
            note: note.clone(),
            at: Some(now_iso()),
        };
        review_value = serde_json::to_value(&r)?;
        reviews.insert(node_id.to_string(), r);
    }
    let file = ReviewFile {
        schema_version: Some(REVIEWS_SCHEMA_VERSION.to_string()),
        reviews,
    };
    let text = serde_json::to_string_pretty(&file).context("serialize reviews.json")?;
    let path = root.join(REVIEWS_REL);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
    }
    atomic_write(&path, format!("{}\n", text).as_bytes()).with_context(|| format!("write {}", path.display()))?;
    Ok(json!({"ok": true, "nodeId": node_id, "review": review_value}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_helpers_match_allowed_states() {
        for s in ["approved", "rejected", "needs_work"] {
            assert!(is_valid_stored_state(s));
            assert!(is_valid_action_state(s));
        }
        assert!(is_valid_action_state("unreviewed"));
        assert!(!is_valid_stored_state("unreviewed"));
        assert!(!is_valid_action_state("pass"));
        assert!(!is_valid_action_state("APPROVED"));
        assert!(!is_valid_action_state(""));
    }
}
