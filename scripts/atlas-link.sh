#!/usr/bin/env bash
# AutoAtlas Auto Link (bash version) for AGENTS.md, CLAUDE.md and
# .cursor/rules/autoatlas.mdc.
#
# AutoAtlas v0.2.1 has no `atlas link` subcommand; this script is the shell
# counterpart of scripts/atlas-link.ps1. It is idempotent: a managed block
# between the BEGIN/END markers is created, replaced or left unchanged, and all
# text outside the markers is kept as-is (LF and CRLF files are both handled
# line by line with the bash builtin readers, so CR characters survive).
# Existing files keep their newline style; new files are UTF-8 (no BOM) with LF
# line endings.
#
# Usage:
#   scripts/atlas-link.sh [--root DIR] [--what-if|-n]
#   scripts/atlas-link.sh --root=DIR
#   scripts/atlas-link.sh --help
#
# Needs: bash (3.2+; tested with 5.3), cat, cmp, mktemp, mkdir, dirname.
# Works on Linux / macOS / Git Bash. It is NOT a POSIX sh/dash script.
#
# Status: executed on the authoring machine with the bash 5.3 shipped in
# portable MinGit for Windows, in temporary directories (fresh, LF, CRLF,
# stale-block, duplicate, WhatIf cases). Not run on Linux or macOS. The
# PowerShell variant is covered by scripts/test-atlas-link.ps1.
# See docs/CI_AND_IDE.md.
set -u

BEGIN_MARKER='<!-- BEGIN AutoAtlas managed block -->'
END_MARKER='<!-- END AutoAtlas managed block -->'
TARGETS=('AGENTS.md' 'CLAUDE.md' '.cursor/rules/autoatlas.mdc')

usage() {
  cat <<'USAGE'
Usage: scripts/atlas-link.sh [--root DIR] [--what-if|-n]

Write or update the AutoAtlas managed block in AGENTS.md, CLAUDE.md and
.cursor/rules/autoatlas.mdc under DIR (default: current directory).

Options:
  --root DIR, --root=DIR   Repository root (must already exist). Default: .
  --what-if, -n            Show what would change; write nothing.
  -h, --help               Show this help.

All other content in the files is preserved. A file that already contains the
current block is left untouched. Malformed or duplicated markers abort that
file without writing.
USAGE
}

ROOT='.'
WHAT_IF=0

while [ "$#" -gt 0 ]; do
  case "$1" in
    --root|-Root)
      if [ "$#" -lt 2 ]; then echo "error: $1 needs a directory" >&2; exit 2; fi
      ROOT="$2"; shift 2 ;;
    --root=*) ROOT="${1#--root=}"; shift ;;
    --what-if|-WhatIf|-n|--dry-run) WHAT_IF=1; shift ;;
    -h|--help) usage; exit 0 ;;
    *) echo "error: unknown argument: $1" >&2; usage >&2; exit 2 ;;
  esac
done

if [ ! -d "$ROOT" ]; then
  echo "error: root directory does not exist: $ROOT" >&2
  exit 1
fi
ROOT="$(cd "$ROOT" && pwd)"

CR="$(printf '\r')"
CRLF="$(printf '\r\n.')"; CRLF="${CRLF%.}"
LF='
'

WORK="$(mktemp -d "${TMPDIR:-/tmp}/autoatlas-link.XXXXXX")"
cleanup() { rm -rf "$WORK"; }
trap cleanup EXIT

# Managed block lines (no trailing newline characters). Keep in sync with
# scripts/atlas-link.ps1 and examples/harness/AGENTS.atlas.md.
BLOCK_LINES=()
while IFS= read -r _bl; do
  BLOCK_LINES+=("$_bl")
done <<'BLOCK_EOF'
<!-- BEGIN AutoAtlas managed block -->
## AutoAtlas：改码前先看图，改完必须过门禁

> 本段由 `scripts/atlas-link.ps1` / `scripts/atlas-link.sh` 生成与更新，请勿手工编辑块内内容；块外内容不受影响。

### 改码前（先看图，再改码）
- 先运行 `atlas analyze .`，读 `.autoatlas/project.map.json`、`.autoatlas/dependency.graph.json`、`.autoatlas/report.md`，确认模块边界与依赖方向。
- 用 `atlas prompt . --goal "<目标>" --module <模块>`（或 `--scope <glob>`）生成任务卡（`.autoatlas/tasks/`、`.autoatlas/prompts/`），按其中的 SCOPE / READ / INVARIANTS / DONE WHEN 约束修改。

### 改码后（用门禁验收）
- 运行 `atlas assess .` 更新质量护照（`.autoatlas/assessment.json`、`passport.md`、`assessment.sarif`）。
- 运行 `atlas gate . --quiet`：退出码 `0` 通过（可含 advisory），`1` 为 BLOCKED 或 UNKNOWN，`2` 为用法 / 执行错误。`2` 与 `UNKNOWN` 都不是通过。
- gate 失败时运行 `atlas fix-prompt . --print`，把 blocking findings 转成修复提示词，逐项修复后重跑 gate。
- 不要为了让门禁变绿而删除 / 跳过测试、放宽 `.autoatlas/quality.yaml`，或把新引入的问题直接 `atlas baseline set` 冻结掉；baseline 只用于经评审的存量债务。

### MCP（支持 MCP 的客户端）
- 启动：`atlas mcp --root <repo>`（stdio，newline-delimited JSON-RPC 2.0）。客户端配置示例：`examples/mcp-config.json`（按本机修改 command / args）。
- 可用工具：`atlas_get_project_map`、`atlas_get_dependency_graph`、`atlas_get_quality_passport`、`atlas_run_gate`、`atlas_generate_task_prompt`（必填 `goal`，可选 `modules` / `scopes` / `id`）、`atlas_generate_fix_prompt`（可选 `id`）。
- 这些工具会读取仓库，并写 `.autoatlas/` 下的报告 / 提示词产物；它们不修改源码，也不是 AI 执行器，不能代替实际修改与验证。

### 边界
- 默认情况下 AutoAtlas 只运行内置静态规则（循环依赖、架构边界、未解析导入、大文件、密钥等）；是否运行构建 / 测试等外部检查取决于当前版本与 `.autoatlas/quality.yaml` 的显式配置。`unknowns` 中的未测项不代表通过。
<!-- END AutoAtlas managed block -->
BLOCK_EOF

# Emit the whole managed block. $1 = target newline style ("$LF" or "$CRLF").
# The last line is printed without a trailing newline; callers add it.
emit_block() {
  local nl="$1" i last
  last=$(( ${#BLOCK_LINES[@]} - 1 ))
  for ((i = 0; i <= last; i++)); do
    if [ "$i" -lt "$last" ]; then
      printf '%s%s' "${BLOCK_LINES[$i]}" "$nl"
    else
      printf '%s' "${BLOCK_LINES[$i]}"
    fi
  done
}

# Emit one original line. $1 = line text (may end in CR), $2 = 1 to add "\n".
# The stored line already contains its CR (for CRLF files), so adding "\n"
# reproduces the original line ending exactly.
emit_original_line() {
  if [ "$2" -eq 1 ]; then
    printf '%s\n' "$1"
  else
    printf '%s' "$1"
  fi
}

count_occurrences() {
  local hay="$1" needle="$2" stripped
  stripped="${hay//"$needle"/}"
  printf '%s' $(( (${#hay} - ${#stripped}) / ${#needle} ))
}

process_file() {
  local rel="$1"
  local file="$ROOT/$rel"
  local out="$WORK/out.cur"
  local action=''

  if [ -d "$file" ]; then
    echo "error  $rel: target is a directory, not a file" >&2
    return 1
  fi

  : > "$out"

  if [ ! -f "$file" ]; then
    emit_block "$LF" >> "$out"
    printf '\n' >> "$out"
    action='create'
  else
    local lines=()
    local line=''
    while IFS= read -r line; do
      lines+=("$line")
    done < "$file"
    local trailing=1
    if [ -n "$line" ]; then
      lines+=("$line")
      trailing=0
    fi

    if [ "${#lines[@]}" -eq 0 ]; then
      # Existing but empty file: same as a fresh file (keep it simple).
      emit_block "$LF" >> "$out"
      printf '\n' >> "$out"
      if cmp -s -- "$file" "$out"; then action='unchanged'; else action='update'; fi
    else
      local i l raw is_crlf=0
      for l in "${lines[@]}"; do
        case "$l" in
          *"$CR") is_crlf=1; break ;;
        esac
      done
      local nl="$LF"
      if [ "$is_crlf" -eq 1 ]; then nl="$CRLF"; fi

      local bidx=-1 eidx=-1 bcount=0 ecount=0
      for ((i = 0; i < ${#lines[@]}; i++)); do
        l="${lines[$i]}"
        raw="${l%"$CR"}"
        if [ "$raw" = "$BEGIN_MARKER" ]; then
          bcount=$((bcount + 1))
          if [ "$bidx" -lt 0 ]; then bidx=$i; fi
        fi
        if [ "$raw" = "$END_MARKER" ]; then
          ecount=$((ecount + 1))
          if [ "$eidx" -lt 0 ]; then eidx=$i; fi
        fi
      done

      # Also count marker text anywhere (catches inline / half-line markers).
      local joined occ_b occ_e
      joined="$(printf '%s\n' "${lines[@]}")"
      occ_b="$(count_occurrences "$joined" "$BEGIN_MARKER")"
      occ_e="$(count_occurrences "$joined" "$END_MARKER")"

      local lastidx=$(( ${#lines[@]} - 1 ))

      if [ "$bcount" -eq 0 ] && [ "$ecount" -eq 0 ] && [ "$occ_b" -eq 0 ] && [ "$occ_e" -eq 0 ]; then
        # No block yet: append the block at the end.
        for ((i = 0; i <= lastidx; i++)); do
          if [ "$i" -eq "$lastidx" ] && [ "$trailing" -eq 0 ]; then
            emit_original_line "${lines[$i]}" 0 >> "$out"
          else
            emit_original_line "${lines[$i]}" 1 >> "$out"
          fi
        done
        if [ "$trailing" -eq 0 ]; then
          # No newline at EOF: insert a blank line before the block.
          printf '%s%s' "$nl" "$nl" >> "$out"
        else
          raw="${lines[$lastidx]%"$CR"}"
          if [ -n "$raw" ]; then
            # Single trailing newline: add one more to get a blank line.
            printf '%s' "$nl" >> "$out"
          fi
          # Otherwise the file already ends with a blank line.
        fi
        emit_block "$nl" >> "$out"
        printf '%s' "$nl" >> "$out"
        action='update'
      elif [ "$bcount" -eq 1 ] && [ "$ecount" -eq 1 ] && [ "$occ_b" -eq 1 ] && [ "$occ_e" -eq 1 ] && [ "$bidx" -lt "$eidx" ]; then
        # Replace exactly the lines from the BEGIN marker through the END marker.
        for ((i = 0; i < bidx; i++)); do
          emit_original_line "${lines[$i]}" 1 >> "$out"
        done
        emit_block "$nl" >> "$out"
        if [ "$eidx" -eq "$lastidx" ] && [ "$trailing" -eq 0 ]; then
          : # original file ended right after the END marker with no newline
        else
          printf '%s' "$nl" >> "$out"
        fi
        for ((i = eidx + 1; i <= lastidx; i++)); do
          if [ "$i" -eq "$lastidx" ] && [ "$trailing" -eq 0 ]; then
            emit_original_line "${lines[$i]}" 0 >> "$out"
          else
            emit_original_line "${lines[$i]}" 1 >> "$out"
          fi
        done
        if cmp -s -- "$file" "$out"; then action='unchanged'; else action='update'; fi
      else
        echo "error  $rel: expected exactly one complete AutoAtlas managed block (begin lines=$bcount end lines=$ecount begin markers=$occ_b end markers=$occ_e); file left untouched" >&2
        return 1
      fi
    fi
  fi

  if [ "$action" = 'unchanged' ]; then
    printf 'unchanged  %s\n' "$rel"
    return 0
  fi
  if [ "$WHAT_IF" -eq 1 ]; then
    printf 'would %s  %s (dry run; nothing written)\n' "$action" "$rel"
    return 0
  fi
  mkdir -p -- "$(dirname -- "$file")"
  cat "$out" > "$file"
  printf '%s  %s\n' "$action" "$rel"
  return 0
}

status=0
for rel in "${TARGETS[@]}"; do
  process_file "$rel" || status=1
done
exit "$status"
