//! Deterministic, dependency-free shields-style SVG badge.
//!
//! The badge is a pure function of two facts: the assessment verdict and the
//! blocking finding count. It embeds no timestamp, absolute path, repository
//! name or random id, so the same input always yields byte-identical SVG. No
//! network and no new dependency is involved: the markup is built by hand and
//! every interpolated string goes through [`escape_xml`].
//!
//! Layout (classic shields "flat" proportions, 20px high, 3px corner radius):
//!
//! ```text
//! +-----------+--------------------------+
//! | AutoAtlas | BLOCKED · 12 blocking    |   <- right segment filled by verdict colour
//! +-----------+--------------------------+
//! ```
//!
//! Colour is never the only signal: the verdict word and the blocking count
//! are printed in the right segment (and repeated in `<title>` / `aria-label`).

/// Left label shown on every badge.
pub const BADGE_LABEL: &str = "AutoAtlas";
/// Badge height in px.
pub const BADGE_HEIGHT: usize = 20;
/// Badge corner radius in px.
pub const BADGE_RADIUS: usize = 3;

/// `PASS` — green background, white ink.
pub const COLOR_PASS: &str = "#1a7f37";
/// `PASS_WITH_ADVISORY` — amber background, dark ink.
pub const COLOR_ADVISORY: &str = "#d29922";
/// `BLOCKED` — red background, white ink.
pub const COLOR_BLOCKED: &str = "#cf222e";
/// `UNKNOWN` (and any unrecognised verdict) — neutral grey, white ink.
pub const COLOR_UNKNOWN: &str = "#57606a";
/// Left label background.
pub const COLOR_LABEL: &str = "#3b4048";
const INK_LIGHT: &str = "#ffffff";
const INK_DARK: &str = "#1f2328";

/// Maximum verdict characters drawn on the badge; longer (unknown) verdicts are
/// elided with `...` so a malformed JSON value cannot produce an unbounded SVG.
const MAX_VERDICT_CHARS: usize = 40;

/// `(background fill, text ink)` for a verdict. Known verdicts are matched
/// case-insensitively after trimming; anything else falls back to the neutral
/// `UNKNOWN` colours.
pub fn verdict_colors(verdict: &str) -> (&'static str, &'static str) {
    match verdict.trim().to_ascii_uppercase().as_str() {
        "PASS" => (COLOR_PASS, INK_LIGHT),
        "PASS_WITH_ADVISORY" => (COLOR_ADVISORY, INK_DARK),
        "BLOCKED" => (COLOR_BLOCKED, INK_LIGHT),
        "UNKNOWN" => (COLOR_UNKNOWN, INK_LIGHT),
        _ => (COLOR_UNKNOWN, INK_LIGHT),
    }
}

/// Escape text for use in XML text nodes and double-quoted attribute values.
///
/// Escapes the five XML predefined entities and drops characters that are not
/// allowed in XML 1.0 (control characters other than tab / LF / CR). Verdicts
/// coming from `--from-json` are untrusted input, so they always pass here.
pub fn escape_xml(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\t' | '\n' | '\r' => out.push(' '),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out
}

fn elided(text: &str, max_chars: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max_chars {
        text.to_string()
    } else {
        let mut out: String = chars[..max_chars.saturating_sub(3)].iter().collect();
        out.push_str("...");
        out
    }
}

/// Canonical verdict text for display. Known verdicts are upper-cased; an
/// empty verdict is shown as `UNKNOWN`; an unrecognised one is kept verbatim
/// (trimmed, elided) and gets the neutral colour.
fn display_verdict(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "UNKNOWN".to_string();
    }
    let upper = trimmed.to_ascii_uppercase();
    match upper.as_str() {
        "PASS" | "PASS_WITH_ADVISORY" | "BLOCKED" | "UNKNOWN" => upper,
        _ => elided(trimmed, MAX_VERDICT_CHARS),
    }
}

/// Deterministic width estimate for 11px bold Verdana-like badge text: roughly
/// 6.6px per ASCII character and 11px for any non-ASCII glyph (e.g. `·`). The
/// rendered `<text>` also carries `textLength` so the layout does not depend on
/// which fallback font the viewer actually has.
fn text_width(text: &str) -> usize {
    let mut width = 0.0f64;
    for ch in text.chars() {
        width += if ch.is_ascii() { 6.6 } else { 11.0 };
    }
    width.ceil() as usize
}

fn fnum(v: f64) -> String {
    // Display for f64 already prints integers without a trailing ".0".
    format!("{v}")
}

/// Render the shields-style SVG for `verdict` + `blocking`.
///
/// The returned string starts with an XML declaration and ends with exactly one
/// newline, so writing it to stdout and to a file produces identical bytes.
pub fn render_badge(verdict: &str, blocking: usize) -> String {
    let shown = display_verdict(verdict);
    let (fill, ink) = verdict_colors(verdict);
    let label = BADGE_LABEL;
    let message = format!("{shown} \u{00b7} {blocking} blocking");
    let accessible = format!("AutoAtlas: {shown}, {blocking} blocking");

    let label_w = text_width(label) + 12;
    let message_w = text_width(&message) + 12;
    let total_w = label_w + message_w;
    let h = BADGE_HEIGHT;

    let label_x = fnum(label_w as f64 / 2.0);
    let message_x = fnum(label_w as f64 + message_w as f64 / 2.0);
    let label_tw = text_width(label);
    let message_tw = text_width(&message);

    let label_xml = escape_xml(label);
    let message_xml = escape_xml(&message);
    let accessible_xml = escape_xml(&accessible);

    let mut svg = String::new();
    svg.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    svg.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{total_w}\" height=\"{h}\" viewBox=\"0 0 {total_w} {h}\" role=\"img\" aria-label=\"{accessible_xml}\">\n"
    ));
    svg.push_str(&format!("  <title>{accessible_xml}</title>\n"));
    svg.push_str("  <defs>\n");
    svg.push_str("    <linearGradient id=\"autoatlas-badge-sheen\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\">\n");
    svg.push_str("      <stop offset=\"0\" stop-color=\"#ffffff\" stop-opacity=\".1\"/>\n");
    svg.push_str("      <stop offset=\"1\" stop-color=\"#000000\" stop-opacity=\".1\"/>\n");
    svg.push_str("    </linearGradient>\n");
    svg.push_str(&format!(
        "    <clipPath id=\"autoatlas-badge-clip\"><rect width=\"{total_w}\" height=\"{h}\" rx=\"{BADGE_RADIUS}\"/></clipPath>\n"
    ));
    svg.push_str("  </defs>\n");
    svg.push_str("  <g clip-path=\"url(#autoatlas-badge-clip)\">\n");
    svg.push_str(&format!("    <rect width=\"{total_w}\" height=\"{h}\" fill=\"{COLOR_LABEL}\"/>\n"));
    svg.push_str(&format!(
        "    <rect x=\"{label_w}\" width=\"{message_w}\" height=\"{h}\" fill=\"{fill}\"/>\n"
    ));
    svg.push_str(&format!(
        "    <rect width=\"{total_w}\" height=\"{h}\" fill=\"url(#autoatlas-badge-sheen)\"/>\n"
    ));
    svg.push_str("  </g>\n");
    svg.push_str("  <g font-family=\"Verdana,Geneva,DejaVu Sans,sans-serif\" font-size=\"11\" font-weight=\"700\" text-anchor=\"middle\">\n");
    // Soft drop shadow first, then the real text (classic shields look).
    svg.push_str(&format!(
        "    <text x=\"{label_x}\" y=\"15\" fill=\"#010101\" fill-opacity=\".3\" textLength=\"{label_tw}\" lengthAdjust=\"spacingAndGlyphs\">{label_xml}</text>\n"
    ));
    svg.push_str(&format!(
        "    <text x=\"{label_x}\" y=\"14\" fill=\"{INK_LIGHT}\" textLength=\"{label_tw}\" lengthAdjust=\"spacingAndGlyphs\">{label_xml}</text>\n"
    ));
    svg.push_str(&format!(
        "    <text x=\"{message_x}\" y=\"15\" fill=\"#010101\" fill-opacity=\".3\" textLength=\"{message_tw}\" lengthAdjust=\"spacingAndGlyphs\">{message_xml}</text>\n"
    ));
    svg.push_str(&format!(
        "    <text x=\"{message_x}\" y=\"14\" fill=\"{ink}\" textLength=\"{message_tw}\" lengthAdjust=\"spacingAndGlyphs\">{message_xml}</text>\n"
    ));
    svg.push_str("  </g>\n");
    svg.push_str("</svg>\n");
    svg
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verdict_colours_cover_all_assessment_verdicts() {
        assert_eq!(verdict_colors("PASS"), (COLOR_PASS, "#ffffff"));
        assert_eq!(verdict_colors("PASS_WITH_ADVISORY"), (COLOR_ADVISORY, "#1f2328"));
        assert_eq!(verdict_colors("BLOCKED"), (COLOR_BLOCKED, "#ffffff"));
        assert_eq!(verdict_colors("UNKNOWN"), (COLOR_UNKNOWN, "#ffffff"));
        assert_eq!(verdict_colors("SOMETHING_ELSE"), (COLOR_UNKNOWN, "#ffffff"));
        // The four meaningful verdicts get four distinct backgrounds.
        let fills = ["PASS", "PASS_WITH_ADVISORY", "BLOCKED", "UNKNOWN"].map(|v| verdict_colors(v).0);
        for i in 0..fills.len() {
            for j in (i + 1)..fills.len() {
                assert_ne!(fills[i], fills[j], "verdict colours must be distinguishable");
            }
        }
    }

    #[test]
    fn escape_xml_escapes_markup_and_drops_illegal_controls() {
        assert_eq!(escape_xml("a&b<c>\"d\"'e'"), "a&amp;b&lt;c&gt;&quot;d&quot;&apos;e&apos;");
        assert_eq!(escape_xml("ok\ttext"), "ok text");
        assert_eq!(escape_xml("bad\u{0001}byte"), "badbyte");
        // Existing entities must not be double-escaped twice: & -> &amp; only.
        assert_eq!(escape_xml("&amp;"), "&amp;amp;");
    }

    #[test]
    fn render_is_a_pure_function_of_the_inputs() {
        assert_eq!(render_badge("BLOCKED", 8), render_badge("BLOCKED", 8));
        assert_ne!(render_badge("BLOCKED", 8), render_badge("BLOCKED", 9));
        assert_ne!(render_badge("BLOCKED", 8), render_badge("PASS", 8));
        assert_eq!(display_verdict(" blocked "), "BLOCKED");
        assert_eq!(display_verdict(""), "UNKNOWN");
        assert_eq!(display_verdict("pass"), "PASS");
    }

    #[test]
    fn unknown_verdict_is_escaped_and_elided() {
        let svg = render_badge("<script>alert(\"x\")</script> & 'q'", 2);
        assert!(!svg.contains("<script>"));
        assert!(svg.contains("&lt;script&gt;alert(&quot;x&quot;)&lt;/script&gt; &amp; &apos;q&apos;"));
        let long = "X".repeat(200);
        let svg = render_badge(&long, 1);
        assert!(svg.contains("..."));
        assert!(!svg.contains(&long));
    }
}
