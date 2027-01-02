#!/usr/bin/env python3
"""AutoAtlas documentation guard (Python standard library only).

Checks every tracked Markdown file for:
  * relative Markdown links whose target file does not exist;
  * references to archived planning documents that no longer live in the repo;
  * the current public claims in README.md / README.en.md,
    docs/TRUST_BENCHMARKS.md and docs/GAP_LIST.md (+ docs/en/GAP_LIST.md).

Usage (from any directory):

    python3 scripts/check_docs.py [--root ROOT] [--json]

Exit code 0 = every check passed, 1 = at least one check failed.
Links inside fenced code blocks and inline code spans are ignored.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
from pathlib import Path
from urllib.parse import unquote

# Planning documents that were archived out of the repository. Any tracked
# Markdown file that still names one of them fails the check.
ARCHIVED_DOCS = (
    "plan.md",
    "PROJECT_MASTER_PLAN.md",
    "PRODUCT_PLAN.md",
    "CORE_GAP_AND_COMPLETION_PLAN.md",
    "LANGUAGE_EVALUATION.md",
    "ATLAS_STUDIO_SPEC.md",
    "QUALITY_CI_INTEGRATION_SPEC.md",
    "GAP_ANALYSIS_AND_PLAN.md",
    "LAUNCH_PLAN.md",
    "RESULTS_SUMMARY.md",
    "advice.md",
)

README_FILES = ("README.md", "README.en.md")
README_REQUIRED = ("291", "290", "Apache-2.0", "-Lite", "--open", "-AutoUpdate")
README_FORBIDDEN = ("GPL-3.0-or-later",)

TRUST_FILE = "docs/TRUST_BENCHMARKS.md"
TRUST_REQUIRED = ("291", "290")

GAP_FILES = ("docs/GAP_LIST.md", "docs/en/GAP_LIST.md")
GAP_REQUIRED = ("G-02",)

# Directories skipped when Markdown files are discovered with os.walk (a
# fallback for --root fixtures / checkouts without git metadata).
SKIP_DIRS = {".git", "target", ".local-archive", "node_modules"}

_FENCE_RE = re.compile(r"^[ \t]{0,3}(`{3,}|~{3,})(.*)$")
_INLINE_CODE_RE = re.compile(r"(?<!`)(`+)(?!`)(.+?)(?<!`)\1(?!`)", re.DOTALL)
_ARCHIVED_RE = re.compile(
    r"(?<![A-Za-z0-9_-])(" + "|".join(re.escape(n) for n in ARCHIVED_DOCS) + r")(?![A-Za-z0-9_-])",
    re.IGNORECASE,
)
_SCHEME_RE = re.compile(r"^[A-Za-z][A-Za-z0-9+.-]*:")
_MD_ESCAPE_RE = re.compile(r"\\([\\`*_{}\[\]()#+\-.!])")


def _repo_root_from_script() -> Path:
    return Path(__file__).resolve().parent.parent


def _rel(path: Path, root: Path) -> str:
    try:
        return path.resolve().relative_to(root.resolve()).as_posix()
    except ValueError:
        return str(path)


def _read_text(path: Path) -> str:
    # utf-8-sig also accepts plain UTF-8 (and strips a BOM when present).
    return path.read_text(encoding="utf-8-sig", errors="replace")


def discover_markdown(root: Path):
    """Return (markdown files, discovery mode).

    Uses ``git ls-files`` when *root* is itself the top of a git work tree;
    otherwise falls back to a directory walk that skips build/cache folders.
    """
    try:
        top = subprocess.run(
            ["git", "-C", str(root), "rev-parse", "--show-toplevel"],
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            timeout=30,
        )
        top_text = top.stdout.decode("utf-8", "replace").strip()
        if top.returncode == 0 and top_text and (
            os.path.normcase(os.path.realpath(top_text)) == os.path.normcase(os.path.realpath(str(root)))
        ):
            listed = subprocess.run(
                ["git", "-C", str(root), "ls-files", "-z", "--", "*.md"],
                stdout=subprocess.PIPE,
                stderr=subprocess.DEVNULL,
                timeout=60,
            )
            if listed.returncode == 0:
                names = [n for n in listed.stdout.decode("utf-8", "surrogateescape").split("\0") if n]
                files = sorted(root / n for n in names if (root / n).is_file())
                return files, "git ls-files"
    except (OSError, subprocess.SubprocessError):
        pass

    files = []
    for dirpath, dirnames, filenames in os.walk(str(root)):
        dirnames[:] = sorted(d for d in dirnames if d not in SKIP_DIRS)
        for name in sorted(filenames):
            if name.lower().endswith(".md"):
                files.append(Path(dirpath) / name)
    return sorted(files), "os.walk"


def strip_fenced_code(text: str) -> str:
    """Blank out fenced code blocks while keeping line numbers stable."""
    out = []
    fence_char = None
    fence_len = 0
    for line in text.splitlines(keepends=True):
        bare = line.rstrip("\r\n")
        m = _FENCE_RE.match(bare)
        if fence_char is None:
            if m and not (m.group(1)[0] == "`" and "`" in m.group(2)):
                fence_char = m.group(1)[0]
                fence_len = len(m.group(1))
                out.append("\n" if line.endswith(("\n", "\r")) else "")
                continue
            out.append(line)
        else:
            if m and m.group(1)[0] == fence_char and len(m.group(1)) >= fence_len and not m.group(2).strip():
                fence_char = None
                fence_len = 0
            out.append("\n" if line.endswith(("\n", "\r")) else "")
    return "".join(out)


def strip_inline_code(text: str) -> str:
    """Blank out inline code spans (keeping newlines) so sample links are ignored."""

    def blank(match):
        return "".join("\n" if ch == "\n" else " " for ch in match.group(0))

    return _INLINE_CODE_RE.sub(blank, text)


def extract_links(text: str):
    """Yield (line_number, destination) for inline Markdown links/images.

    *text* must already have fenced code and inline code spans removed.
    Handles ``[label](dest)`` / ``![alt](dest)``, balanced parentheses in
    the destination, ``<dest with spaces>`` and optional link titles.
    """
    links = []
    n = len(text)
    i = 0
    while True:
        j = text.find("](", i)
        if j < 0:
            break
        # Ignore an escaped closing bracket: \](
        backslashes = 0
        k = j - 1
        while k >= 0 and text[k] == "\\":
            backslashes += 1
            k -= 1
        if backslashes % 2 == 1:
            i = j + 2
            continue

        p = j + 2
        while p < n and text[p] in " \t":
            p += 1
        if p < n and text[p] == "<":
            q = text.find(">", p + 1)
            if q < 0:
                i = j + 2
                continue
            dest = text[p + 1 : q]
            end = q + 1
        else:
            depth = 0
            q = p
            while q < n:
                ch = text[q]
                if ch == "\\" and q + 1 < n:
                    q += 2
                    continue
                if ch in " \t\r\n":
                    break
                if ch == "(":
                    depth += 1
                elif ch == ")":
                    if depth == 0:
                        break
                    depth -= 1
                q += 1
            dest = text[p:q]
            end = q

        # Optional title, then the closing ")".
        r = end
        while r < n and text[r] in " \t\r\n":
            r += 1
        closed = False
        if r < n and text[r] == ")":
            closed = True
        elif r < n and text[r] in "\"'(":
            closer = ")" if text[r] == "(" else text[r]
            t = r + 1
            while t < n:
                if text[t] == "\\" and t + 1 < n:
                    t += 2
                    continue
                if text[t] == closer:
                    break
                t += 1
            if t < n:
                r = t + 1
                while r < n and text[r] in " \t\r\n":
                    r += 1
                closed = r < n and text[r] == ")"
        if closed and dest.strip():
            links.append((text.count("\n", 0, j) + 1, dest.strip()))
        i = j + 2
    return links


def is_external(dest: str) -> bool:
    d = dest.strip()
    if not d or d.startswith("#") or d.startswith("//"):
        return True
    return bool(_SCHEME_RE.match(d))


def check_links(root: Path, files):
    issues = []
    total = 0
    for md in files:
        cleaned = strip_inline_code(strip_fenced_code(_read_text(md)))
        for line, dest in extract_links(cleaned):
            if is_external(dest):
                continue
            unescaped = _MD_ESCAPE_RE.sub(r"\1", dest)
            path_part = unescaped.split("#", 1)[0].split("?", 1)[0]
            if not path_part:
                continue  # same-page anchor only
            path_part = unquote(path_part.replace("\\", "/"))
            total += 1
            if path_part.startswith("/"):
                target = root / path_part.lstrip("/")
            else:
                target = md.parent / path_part
            try:
                exists = target.exists()
            except OSError:
                exists = False
            if not exists:
                norm = os.path.normpath(str(target))
                issues.append(f"{_rel(md, root)}:{line} -> {dest} (missing target: {norm})")
    summary = f"{len(files)} markdown files, {total} relative links checked, {len(issues)} broken"
    return {"id": "relative-links", "ok": not issues, "summary": summary, "issues": issues}


def check_archived(root: Path, files):
    issues = []
    for md in files:
        text = _read_text(md)
        for m in _ARCHIVED_RE.finditer(text):
            line = text.count("\n", 0, m.start()) + 1
            issues.append(f"{_rel(md, root)}:{line} references archived document '{m.group(0)}'")
    if issues:
        summary = f"{len(issues)} reference(s) to archived documents"
    else:
        summary = f"0 references to archived documents in {len(files)} markdown files"
    return {"id": "archived-documents", "ok": not issues, "summary": summary, "issues": issues}


def check_readme(root: Path):
    issues = []
    present = []
    for name in README_FILES:
        p = root / name
        if not p.is_file():
            issues.append(f"{name}: file is missing")
            continue
        text = _read_text(p)
        missing = [token for token in README_REQUIRED if token not in text]
        if missing:
            issues.append(f"{name}: missing required token(s): " + ", ".join(missing))
        for bad in README_FORBIDDEN:
            if bad.lower() in text.lower():
                issues.append(f'{name}: contains forbidden token "{bad}"')
        archived = sorted({m.group(0) for m in _ARCHIVED_RE.finditer(text)}, key=str.lower)
        if archived:
            issues.append(f"{name}: contains archived document name(s): " + ", ".join(archived))
        if not missing:
            present.append(name)
    if issues:
        summary = "README claim check failed"
    else:
        summary = (
            "README.md + README.en.md contain " + ", ".join(README_REQUIRED)
            + "; no GPL-3.0-or-later or archived document names"
        )
    return {"id": "readme-claims", "ok": not issues, "summary": summary, "issues": issues}


def check_token_file(root: Path, check_id: str, rel_path: str, required, label: str):
    issues = []
    p = root / rel_path
    if not p.is_file():
        issues.append(f"{rel_path}: file is missing")
    else:
        text = _read_text(p)
        missing = [token for token in required if token not in text]
        if missing:
            issues.append(f"{rel_path}: missing required token(s): " + ", ".join(missing))
    if issues:
        summary = f"{rel_path} check failed"
    else:
        summary = f"{rel_path} contains " + ", ".join(required)
    return {"id": check_id, "ok": not issues, "summary": summary, "issues": issues}


def check_gap_list(root: Path):
    issues = []
    for rel_path in GAP_FILES:
        p = root / rel_path
        if not p.is_file():
            issues.append(f"{rel_path}: file is missing")
            continue
        text = _read_text(p)
        missing = [token for token in GAP_REQUIRED if token not in text]
        if missing:
            issues.append(f"{rel_path}: missing required token(s): " + ", ".join(missing))
    if issues:
        summary = "GAP_LIST check failed"
    else:
        summary = " and ".join(GAP_FILES) + " contain " + ", ".join(GAP_REQUIRED)
    return {"id": "gap-list", "ok": not issues, "summary": summary, "issues": issues}


def build_report(root: Path):
    files, mode = discover_markdown(root)
    checks = [
        check_links(root, files),
        check_archived(root, files),
        check_readme(root),
        check_token_file(root, "trust-benchmarks", TRUST_FILE, TRUST_REQUIRED, "TRUST_BENCHMARKS"),
        check_gap_list(root),
    ]
    passed = sum(1 for c in checks if c["ok"])
    failed = len(checks) - passed
    return {
        "ok": failed == 0,
        "root": str(root),
        "discovery": mode,
        "markdownFiles": len(files),
        "passed": passed,
        "failed": failed,
        "checks": checks,
    }


def print_human(report) -> None:
    print("AutoAtlas documentation check")
    print(f"root: {report['root']}")
    print(f"markdown files: {report['markdownFiles']} (discovered via {report['discovery']})")
    print()
    for check in report["checks"]:
        status = "PASS" if check["ok"] else "FAIL"
        print(f"[{status}] {check['id']}: {check['summary']}")
        for issue in check["issues"]:
            print(f"    - {issue}")
    print()
    result = "PASS" if report["ok"] else "FAIL"
    print(f"RESULT: {result} ({report['passed']}/{report['passed'] + report['failed']} checks passed)")


def main(argv=None) -> int:
    for stream in (sys.stdout, sys.stderr):
        try:
            stream.reconfigure(errors="backslashreplace")
        except (AttributeError, ValueError):
            pass

    parser = argparse.ArgumentParser(
        description="Check AutoAtlas Markdown relative links, archived-doc references and current public claims."
    )
    parser.add_argument(
        "--root",
        default=None,
        help="repository root to check (default: parent directory of this script)",
    )
    parser.add_argument("--json", action="store_true", help="print the report as a single JSON object")
    args = parser.parse_args(argv)

    root = Path(args.root).resolve() if args.root else _repo_root_from_script()
    if not root.is_dir():
        report = {
            "ok": False,
            "root": str(root),
            "error": f"root directory not found: {root}",
            "passed": 0,
            "failed": 1,
            "checks": [],
        }
        if args.json:
            print(json.dumps(report, ensure_ascii=False, indent=2))
        else:
            print(f"[FAIL] root directory not found: {root}")
            print("RESULT: FAIL (0/1 checks passed)")
        return 1

    report = build_report(root)
    if args.json:
        print(json.dumps(report, ensure_ascii=False, indent=2))
    else:
        print_human(report)
    return 0 if report["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
