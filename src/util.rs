use sha2::{Digest, Sha256};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

pub fn short_hash(text: &str) -> String {
    let mut h = Sha256::new();
    h.update(text.as_bytes());
    let out = h.finalize();
    out.iter().take(4).map(|b| format!("{:02x}", b)).collect()
}

/// Lower-case hex SHA-256 of arbitrary bytes (used by content locks in the structure policy).
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    let out = h.finalize();
    out.iter().map(|b| format!("{:02x}", b)).collect()
}

/// Write `bytes` to `path` through a sibling temp file + rename so readers never see a partial file.
/// Creates the parent directory when missing. Returns an I/O error unchanged on failure.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let parent = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    std::fs::create_dir_all(parent)?;
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "file".to_string());
    let tmp = parent.join(format!(".{}.tmp-{}-{}", name, std::process::id(), nanos()));
    let result = (|| -> std::io::Result<()> {
        std::fs::write(&tmp, bytes)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

pub fn normalize_path(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    let replaced = path.replace('\\', "/");
    for seg in replaced.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if let Some(last) = parts.last() {
                    if *last != ".." {
                        parts.pop();
                        continue;
                    }
                }
                parts.push("..");
            }
            other => parts.push(other),
        }
    }
    if parts.is_empty() { ".".to_string() } else { parts.join("/") }
}

pub fn dirname(path: &str) -> String {
    match path.rsplit_once('/') {
        Some((d, _)) if !d.is_empty() => d.to_string(),
        _ => ".".to_string(),
    }
}

pub fn basename(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_string()
}

pub fn module_for(path: &str) -> String {
    dirname(path)
}

pub fn module_id(path: &str) -> String {
    format!("mod:{}", path)
}

pub fn module_name(path: &str) -> String {
    if path == "." || path.is_empty() {
        "(root)".to_string()
    } else {
        path.rsplit('/').next().unwrap_or(path).to_string()
    }
}

pub fn extension(path: &str) -> String {
    path.rsplit('.').next().unwrap_or("").to_lowercase()
}

pub fn is_test_path(path: &str) -> bool {
    let lower = path.to_lowercase();
    let segs: Vec<&str> = lower.split('/').collect();
    if segs.iter().any(|s| *s == "test" || *s == "tests" || *s == "__tests__") {
        return true;
    }
    let name = basename(&lower);
    name.contains(".test.") || name.contains(".spec.") || name.starts_with("test_")
        || name.ends_with("_test.py") || name.ends_with("_test.cpp") || name.ends_with("_test.cc")
        || name.ends_with("test.java") || name.ends_with("tests.java")
}

pub fn line_of(text: &str, byte_idx: usize) -> usize {
    text[..byte_idx.min(text.len())].bytes().filter(|b| *b == b'\n').count() + 1
}

pub fn truncate_lines(text: &str, max_chars: usize) -> (String, bool) {
    if text.len() <= max_chars {
        return (text.to_string(), false);
    }
    let mut cut = String::new();
    for (i, line) in text.split_inclusive('\n').enumerate() {
        if cut.len() + line.len() > max_chars {
            break;
        }
        let _ = i;
        cut.push_str(line);
    }
    if cut.is_empty() {
        // fall back to a char-boundary-safe prefix
        cut = text.chars().take(max_chars).collect();
    }
    (cut, true)
}

pub fn nanos() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
}

pub fn read_json(path: &std::path::Path) -> Option<serde_json::Value> {
    std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok())
}
