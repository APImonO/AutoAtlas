//! Compact audit summary (`atlas audit` / `atlas audit --json`) plus the
//! tolerant reader used by `atlas badge --from-json`.
//!
//! `audit` is a thin presentation layer over the existing assessment: it does
//! not re-implement any gate logic and it does not change the assessment
//! itself. The exit-code contract mirrors `atlas gate`:
//! `0` = PASS / PASS_WITH_ADVISORY, `1` = BLOCKED / UNKNOWN, `2` = runtime
//! error (produced by `main`, exactly like every other subcommand).
//!
//! The compact JSON document intentionally carries no timestamp, absolute path
//! or tool version so that auditing an unchanged repository is byte-stable and
//! can be piped straight into `atlas badge --from-json -`.

use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::model::Assessment;

/// Version of the compact `atlas audit --json` document.
pub const AUDIT_SCHEMA_VERSION: &str = "1";
/// `kind` discriminator of the compact `atlas audit --json` document.
pub const AUDIT_KIND: &str = "autoatlas.audit";

/// Exit code for a verdict, identical to `atlas gate`: only `BLOCKED` and
/// `UNKNOWN` are non-zero; anything else (PASS / PASS_WITH_ADVISORY) is 0.
pub fn gate_exit_code(verdict: &str) -> i32 {
    if verdict == "BLOCKED" || verdict == "UNKNOWN" {
        1
    } else {
        0
    }
}

/// Compact passport summary printed by `atlas audit` (and emitted by `--json`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AuditSummary {
    pub schema_version: String,
    pub kind: String,
    pub repo_name: String,
    pub verdict: String,
    pub blocking: usize,
    pub advisory: usize,
    pub cycles: usize,
    pub boundary_violations: usize,
    pub unresolved_imports: usize,
    pub languages: usize,
}

impl AuditSummary {
    /// Project an [`Assessment`] onto the compact summary. Pure: no I/O, no
    /// clock, no environment access.
    pub fn from_assessment(a: &Assessment) -> Self {
        Self {
            schema_version: AUDIT_SCHEMA_VERSION.to_string(),
            kind: AUDIT_KIND.to_string(),
            repo_name: a.repo_name.clone(),
            verdict: a.verdict.clone(),
            blocking: a.blocking_count,
            advisory: a.advisory_count,
            cycles: a.metrics.cycles,
            boundary_violations: a.metrics.boundary_violations,
            unresolved_imports: a.metrics.unresolved_imports,
            languages: a.metrics.languages,
        }
    }

    /// `atlas gate` exit-code contract (0 pass / 1 BLOCKED or UNKNOWN).
    pub fn exit_code(&self) -> i32 {
        gate_exit_code(&self.verdict)
    }

    /// Compact single-line JSON (no pretty printing, no trailing newline).
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("AuditSummary is always JSON-serializable")
    }

    /// Human-readable summary: one header line, the verdict, then every counter
    /// on a single grep-friendly line (ASCII digits/labels, two spaces between
    /// counters). No ANSI colour, no clock, no absolute path.
    pub fn render_text(&self) -> String {
        format!(
            "AutoAtlas Audit \u{2014} {}\nVerdict: {}\nblocking: {}  advisory: {}  cycles: {}  boundary: {}  unresolved: {}  languages: {}\n",
            self.repo_name,
            self.verdict,
            self.blocking,
            self.advisory,
            self.cycles,
            self.boundary_violations,
            self.unresolved_imports,
            self.languages
        )
    }
}

/// The only two facts a badge needs. Kept separate from [`AuditSummary`] so a
/// caller may pass a minimal `{"verdict": "...", "blocking": N}` document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadgeInput {
    pub verdict: String,
    pub blocking: usize,
}

impl BadgeInput {
    pub fn from_assessment(a: &Assessment) -> Self {
        Self { verdict: a.verdict.clone(), blocking: a.blocking_count }
    }
}

fn blocking_from_value(value: &Value) -> Result<usize> {
    let n = value
        .as_u64()
        .ok_or_else(|| anyhow!("`blocking` must be a non-negative integer"))?;
    usize::try_from(n).map_err(|_| anyhow!("`blocking` is too large for this platform"))
}

/// Decode raw `--from-json` bytes to text.
///
/// `atlas audit --json` writes UTF-8, so plain UTF-8 is the primary format.
/// Windows PowerShell 5.1's `>` / `Out-File` redirection, however, writes
/// UTF-16 with a BOM, and `Out-File -Encoding UTF8` writes UTF-8 *with* a BOM;
/// both are accepted here so the obvious `audit --json > audit.json` recipe
/// works on Windows too. A missing BOM is always read as UTF-8 (never guessed).
pub fn decode_json_bytes(bytes: &[u8]) -> Result<String> {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8(rest.to_vec()).context("--from-json input is not valid UTF-8");
    }
    let utf16 = |rest: &[u8], little_endian: bool| -> Result<String> {
        if rest.len() % 2 != 0 {
            bail!("--from-json input has an odd number of UTF-16 bytes");
        }
        let units: Vec<u16> = rest
            .chunks_exact(2)
            .map(|c| if little_endian { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) })
            .collect();
        String::from_utf16(&units).context("--from-json input is not valid UTF-16")
    };
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return utf16(rest, true);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return utf16(rest, false);
    }
    String::from_utf8(bytes.to_vec()).context("--from-json input is not valid UTF-8")
}

/// Read the badge facts from JSON text. Accepted shapes:
///
/// * compact `atlas audit --json` output: `{ "verdict": "BLOCKED", "blocking": 8, ... }`
/// * a full Assessment document (e.g. `.autoatlas/assessment.json`):
///   `{ "verdict": "BLOCKED", "blockingCount": 8, ... }`
/// * a minimal `{ "verdict": "PASS", "blocking": 0 }` object.
///
/// Only `verdict` (non-empty string) and the blocking count are required; every
/// other field is ignored. Errors are explicit so a malformed pipeline fails
/// loudly (exit 2) instead of rendering a misleading badge.
pub fn badge_input_from_json_str(text: &str) -> Result<BadgeInput> {
    let value: Value = serde_json::from_str(text).context("invalid JSON in --from-json input")?;
    let obj = value
        .as_object()
        .ok_or_else(|| anyhow!("--from-json expects a JSON object (audit summary or assessment)"))?;

    let verdict = match obj.get("verdict") {
        Some(Value::String(s)) if !s.trim().is_empty() => s.trim().to_string(),
        Some(Value::String(_)) | None => bail!("--from-json input has no non-empty `verdict`"),
        Some(_) => bail!("--from-json `verdict` must be a string"),
    };

    let blocking_value = match obj.get("blocking") {
        Some(v) => v,
        None => obj
            .get("blockingCount")
            .ok_or_else(|| anyhow!("--from-json input has no `blocking` (or `blockingCount`) count"))?,
    };
    let blocking = blocking_from_value(blocking_value)
        .context("invalid blocking count in --from-json input")?;

    Ok(BadgeInput { verdict, blocking })
}

/// Byte-level entry point for `--from-json` (file or stdin): decodes UTF-8
/// (optionally with BOM) or BOM-marked UTF-16, then parses the badge facts.
pub fn badge_input_from_json_bytes(bytes: &[u8]) -> Result<BadgeInput> {
    let text = decode_json_bytes(bytes)?;
    badge_input_from_json_str(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_exit_code_matches_gate_contract() {
        assert_eq!(gate_exit_code("PASS"), 0);
        assert_eq!(gate_exit_code("PASS_WITH_ADVISORY"), 0);
        assert_eq!(gate_exit_code("BLOCKED"), 1);
        assert_eq!(gate_exit_code("UNKNOWN"), 1);
    }

    #[test]
    fn badge_input_reads_compact_and_assessment_shapes() {
        let compact = r#"{"verdict":"BLOCKED","blocking":8,"advisory":1}"#;
        assert_eq!(
            badge_input_from_json_str(compact).unwrap(),
            BadgeInput { verdict: "BLOCKED".into(), blocking: 8 }
        );
        let assessment = r#"{"verdict":"PASS","blockingCount":0,"advisoryCount":0}"#;
        assert_eq!(
            badge_input_from_json_str(assessment).unwrap(),
            BadgeInput { verdict: "PASS".into(), blocking: 0 }
        );
    }

    #[test]
    fn json_bytes_decode_handles_utf8_bom_and_utf16_redirection_output() {
        let compact = r#"{"verdict":"BLOCKED","blocking":8}"#;
        assert_eq!(badge_input_from_json_bytes(compact.as_bytes()).unwrap().blocking, 8);

        // UTF-8 with BOM (PowerShell 5.1 `Out-File -Encoding UTF8`).
        let mut utf8_bom = vec![0xEF, 0xBB, 0xBF];
        utf8_bom.extend_from_slice(compact.as_bytes());
        assert_eq!(badge_input_from_json_bytes(&utf8_bom).unwrap().verdict, "BLOCKED");

        // UTF-16LE with BOM (PowerShell 5.1 `>` / `Out-File` default).
        let mut le = vec![0xFF, 0xFE];
        for u in compact.encode_utf16() {
            le.extend_from_slice(&u.to_le_bytes());
        }
        assert_eq!(
            badge_input_from_json_bytes(&le).unwrap(),
            BadgeInput { verdict: "BLOCKED".into(), blocking: 8 }
        );

        // UTF-16BE with BOM.
        let mut be = vec![0xFE, 0xFF];
        for u in compact.encode_utf16() {
            be.extend_from_slice(&u.to_be_bytes());
        }
        assert_eq!(badge_input_from_json_bytes(&be).unwrap().blocking, 8);

        // No BOM -> strictly UTF-8; invalid bytes / odd UTF-16 fail explicitly.
        assert!(badge_input_from_json_bytes(&[0xFF, 0x00, 0xFE]).is_err());
        assert!(badge_input_from_json_bytes(&[0xFF, 0xFE, 0x7B, 0x00, 0x22]).is_err());
        assert!(badge_input_from_json_bytes(b"").is_err());
    }

    #[test]
    fn badge_input_rejects_malformed_documents() {
        for bad in [
            "",
            "not json",
            "[]",
            r#"{"blocking":1}"#,
            r#"{"verdict":"","blocking":1}"#,
            r#"{"verdict":7,"blocking":1}"#,
            r#"{"verdict":"PASS"}"#,
            r#"{"verdict":"PASS","blocking":-1}"#,
            r#"{"verdict":"PASS","blocking":"3"}"#,
            r#"{"verdict":"PASS","blocking":1.5}"#,
        ] {
            assert!(badge_input_from_json_str(bad).is_err(), "should reject: {bad}");
        }
    }
}
