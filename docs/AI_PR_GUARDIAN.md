# AI-PR Guardian：给 Bot 开的 PR 多加一道门

> **状态：⚠ 示例，未在 GitHub 托管 runner 实测。**
> 本地的 [`examples/workflows/ai-pr-guardian.yml`](../examples/workflows/ai-pr-guardian.yml) 只用 PyYAML 6.0
> `safe_load` 做过解析和结构断言（见 §8）；AutoAtlas Action、`gh pr comment`、`upload-sarif` 均**没有**
> 在 GitHub 上实际跑过。把它复制进真实仓库前，请先在测试仓库验证。
>
> 相关入口：`atlas audit` / `atlas badge` 见 [README 的 5 分钟快速开始](../README.md)。
> 通用的 AutoAtlas CI 接入（对所有 PR 的常规门禁、SARIF、baseline）仍以 [`docs/CI_AND_IDE.md`](CI_AND_IDE.md) 为准。

---

## 1. 它做什么

由 GitHub Bot 账号（GitHub App，例如 `dependabot[bot]`、`renovate[bot]`，或接入后以 App 身份开 PR 的 coding agent）开的 PR，
往往自动化、改得多、提交快，人工逐行看不过来。**AI-PR Guardian** 在这类 PR 上追加一道确定性门禁，并把结果变成两样可以马上看的东西：

1. **PR 评论**：贴出 Quality Passport 摘要（Verdict、blocking / advisory、门禁表、findings 开头……）；
2. **SARIF 上传**：把 `.autoatlas/assessment.sarif` 送到 GitHub code scanning（仓库套餐允许时）。

流程（全部在同一个 job 内）：

```
pull_request 事件（作者 user.type == 'Bot'）
        │
        ▼
checkout PR head → 清理旧产物 → atlas gate --quiet
        │                                   │
   exit 0（PASS /                    exit 1（BLOCKED / UNKNOWN）
   PASS_WITH_ADVISORY）              或 exit 2（用法 / 执行错误）
        │                                   │
        ├──→ 生成护照摘要 → best-effort gh pr comment
        ├──→ best-effort upload-sarif（仅当 SARIF 文件存在）
        │                                   │
        ▼                                   ▼
最终步骤判定 gate 步骤是否 success：success → 通过；否则 exit 1 → **job 失败**
```

**它不是对「所有 PR 的门禁」的替代品**：常规的 `gate` / required check 应继续覆盖所有 PR；本示例只在
`github.event.pull_request.user.type == 'Bot'` 时运行，是叠在上面的一层。

---

## 2. 怎么用

1. 把 [`examples/workflows/ai-pr-guardian.yml`](../examples/workflows/ai-pr-guardian.yml) 复制到消费仓库的
   `.github/workflows/ai-pr-guardian.yml`。
2. 示例已指向已公开的源码仓库与预览 tag：

   ```yaml
   uses: APImonO/AutoAtlas@v0.3.0-preview   # 已发布；更稳妥可固定到 commit SHA
   ```

   如果 fork/改名，改成你的 `owner/repo@ref`。**⚠ AutoAtlas Action 尚未在 GitHub 托管 runner 实测**（仅本地 YAML/结构检查），所以首次使用时请先用测试 PR 验证；本仓库内自测的 `uses: ./` 写法见 `docs/CI_AND_IDE.md` §3.1（本示例用外部消费仓库方式，所以不写 `uses: ./`）。
3. 确认消费仓库有可用的 `.autoatlas/quality.yaml`（`atlas init .` 可生成，提交它）；没有配置时评估会退回内置默认配置。
4. 先用测试仓库的一个 Bot PR 验证：评论、SARIF、失败时 job 是否真的红；再决定是否推广。

> 现有 [`action.yml`](../action.yml) 没有新增输入或输出，默认仍是 `gate --quiet`。它每次运行都会在 action 自己的目录里
> 从源码 `cargo build --release`（没有缓存），所以**每个 Bot PR 都要花时间编译 Rust**；如果觉得慢，可在跑顺之后
> 再自己加缓存、预构建二进制或把条件收窄到标签 / 路径，但那已经超出本示例的本地验证范围。

---

## 3. 哪些 PR 会被判定为 Bot（以及为什么这不够）

工作流的 job 条件是：

```yaml
if: github.event.pull_request.user.type == 'Bot'
```

`github.event.pull_request.user` 是**开 PR 的账号**，`type` 来自 GitHub 的事件载荷。典型情况：

| PR 的来源 | `user.type` | 是否触发本示例 |
|---|---|---|
| GitHub App / GitHub 官方 bot 以自身身份开 PR（如 `dependabot[bot]`、`renovate[bot]`、部分 coding agent 集成） | `Bot` | ✅ 触发 |
| 人类在本地用 Claude Code / Cursor / Codex 等改代码，再用自己的账号 `git push` / 开 PR | `User` | ❌ 不触发 |
| 团队用 PAT、deploy key 或普通「机器用户」推分支并开 PR | `User` | ❌ 不触发 |
| 人类在 Bot 开的 PR 分支上追加 commit（PR 作者仍是 bot） | `Bot`（PR 作者未变） | ✅ 仍触发 |
| Bot 从 fork 开 PR | `Bot` | ✅ 触发 job，但 token 只读，评论 / SARIF 可能失败（见 §7） |

**这是类型过滤，不是 AI 来源鉴定。** 人类用 AI 工具改的 PR 不会触发；一个被攻陷或配置错误的 bot 账号仍会触发；
`user.type` 也不是「代码是否可信」的证明。若需要扩大 / 收窄，可自行组合条件（均未在示例里启用、未实测）：

- 按标签：`contains(github.event.pull_request.labels.*.name, 'ai-assisted')`——需要有人或机器人打标签，标签可被有写权限的人改；
- 按 `github.actor` / `github.triggering_actor`——`synchronize` 时 actor 可能是人类，不等于 PR 作者；
- 按 commit author / `Co-authored-by` trailer / 分支名前缀——都可伪造或遗漏，只是启发式线索。

建议：**常规 `gate` 对所有 PR 都保留**，Guardian 只作为 Bot PR 的额外可见性与复核入口；真正阻断依赖 required check +
分支保护 + 人工复核（见 `docs/CI_AND_IDE.md` §4）。

---

## 4. 步骤与权限

工作流有 7 个 step（`jobs.guardian.steps`）：

| # | step | 做什么 |
|---|---|---|
| 1 | `Checkout PR head` | `actions/checkout@v4`，`ref: github.event.pull_request.head.sha`，`persist-credentials: false` |
| 2 | `Clear stale assessment artifacts` | 删除可能残留（或被 PR 强制提交）的 `passport.md` / `assessment.sarif` / `assessment.json`，避免误贴旧护照；**不删** `quality.yaml`、`baseline.json` |
| 3 | `Run AutoAtlas Gate` | `uses: APImonO/AutoAtlas@v0.3.0-preview`，`args: gate --quiet`；`id: atlas_gate`，`continue-on-error: true` |
| 4 | `Prepare PR comment from Quality Passport` | `if: always()`，`continue-on-error: true`；从 `.autoatlas/passport.md` 生成评论文件到 `$RUNNER_TEMP`，输出 `comment_file`；没有护照时写回退说明 |
| 5 | `Upload SARIF to code scanning (best effort)` | `if: always() && hashFiles('.autoatlas/assessment.sarif') != ''`；`github/codeql-action/upload-sarif@v3`；`continue-on-error: true` |
| 6 | `Post PR comment (best effort)` | `if: always() && steps.comment.outputs.comment_file != ''`；`gh pr comment ... --body-file`；`continue-on-error: true` |
| 7 | `Enforce gate result` | `if: always()`；`steps.atlas_gate.outcome != 'success'` → `exit 1`，否则放行 |

权限（最小化，写权限只在 job 级）：

```yaml
permissions:            # 顶层默认
  contents: read

jobs:
  guardian:
    permissions:
      contents: read           # checkout
      pull-requests: write     # gh pr comment
      security-events: write   # upload-sarif
```

- 没有 `actions: write`、`packages: write`、`contents: write`；没有引用任何 `secrets.*`。
- `GH_TOKEN: ${{ github.token }}` 只出现在评论那一步的 `env` 里；`persist-credentials: false` 避免 checkout 把凭据写进 git 配置。
- `security-events: write` 是 `upload-sarif` 需要的（私有仓库 / GHES 可能还要求 `actions: read` 等，按 GitHub 当前文档补充；本示例未验证）。
- 组织 / 仓库若把默认 token 权限设为只读，job 级 `permissions:` 只能在允许的上限内提升；fork 与 Dependabot PR 的 token 还会被 GitHub 降为只读（见 §7）。
- `concurrency` 按 PR 号分组并 `cancel-in-progress: true`，同一 PR 的新 push 会取消旧运行，减少重复评论；`timeout-minutes: 30` 给从源码构建 + 评估留余量（编译很慢，见 §2）。

---

## 5. 为什么 `continue-on-error` 没有吞掉门禁

Gate 步骤故意 `continue-on-error: true`，是为了让失败的运行**仍有机会**贴评论、传 SARIF；
真正的放行与否由**最后一个独立的 `Enforce gate result` 步骤**决定，它没有 `continue-on-error`：

```yaml
- name: Enforce gate result
  if: always()
  env:
    GATE_OUTCOME: ${{ steps.atlas_gate.outcome }}
  run: |
    set -euo pipefail
    if [ "$GATE_OUTCOME" != "success" ]; then
      echo "::error::AutoAtlas Gate did not pass (outcome: ${GATE_OUTCOME}); ..."
      exit 1
    fi
```

`steps.<id>.outcome` 是步骤自身的结果（`success` / `failure` / `cancelled` / `skipped`），不会被 `continue-on-error`
改写；`conclusion` 才会。对应关系：

| `atlas_gate` 的 outcome | 可能原因 | 评论 / SARIF | 最终步骤 | job 结论 |
|---|---|---|---|---|
| `success` | gate exit 0（PASS / PASS_WITH_ADVISORY） | 尝试 | 通过 | ✅ 绿 |
| `failure` | gate exit 1（BLOCKED / UNKNOWN，产物通常已写出） | 尝试；评论带护照摘要 | `exit 1` | ❌ 红 |
| `failure` | gate exit 2、构建失败、Action 无法解析（可能没有产物） | SARIF 跳过；评论写回退说明 | `exit 1` | ❌ 红 |
| `skipped` | 前序 checkout 等失败 | `if: always()` 仍尽量运行；拿不到的部分跳过 | `exit 1` | ❌ 红 |

评论生成、评论发布与 SARIF 上传这三个附加步骤自身也都 `continue-on-error: true`：它们失败（例如 fork token 只读、
code scanning 未开通、评论脚本出错）只影响附加输出，**不会把 gate 的失败改成功，也不会单独把 gate 的通过改失败**。因此：

- 不要给最后的 `Enforce gate result` 加 `continue-on-error: true` 或 `|| true`；
- 不要删掉最后的判定步而只留 `continue-on-error: true` 的 Gate 步骤——那才会吞掉门禁；
- 如果你去掉 Gate 步骤的 `continue-on-error`，Gate 失败时 job 也会失败，且 `if: always()` 的步骤仍会运行，最后一步仍 fail closed。

> ⚠ 本地只验证了 YAML 里这些键 / 表达式存在且结构正确，没有在 GitHub 上观察 `outcome` 的实际行为。

---

## 6. 评论与 SARIF 具体贴什么

### 6.1 PR 评论（best effort）

评论由 `gh pr comment "$PR_NUMBER" --repo "$GITHUB_REPOSITORY" --body-file "$COMMENT_FILE"` 发布，`GH_TOKEN` 使用
`${{ github.token }}`（`pull-requests: write`）；`gh` 在 `ubuntu-latest` 上预装（本环境未实际调用过）。

内容只来自该次 workflow run 的 gate 生成的 `.autoatlas/passport.md`：

- 开头说明 gate 步骤的 outcome（failure 可能是 exit 1 或 exit 2，具体看日志）；
- 附该次 workflow run 的链接；
- `passport.md` 的**前 60 行**，每行截到 **400 字符**，放在 `<details>` 里的代码块中；反引号与 `~` 被替换成单引号，
  防止护照内容提前闭合围栏后注入 Markdown；
- 没有护照时（构建失败 / exit 2 早期失败）只发一段回退说明，不假装有结果；
- 不贴完整日志、不读环境变量或 secrets。AutoAtlas 的 `secret` 规则本身不输出明文，但评论里仍会出现文件名、
  finding 文案等**来自 PR 仓库的内容**——所以它被当数据包在代码围栏里，不要移除截断与转义、不要把原始 findings
  直接拼进 Markdown / HTML。

每个触发的运行都会**新增**一条评论；同一 PR 反复 push 会刷屏。可自行改为只在失败时评论
（例如给评论步骤加 `steps.atlas_gate.outcome != 'success'`），或换成更新同一条评论——这些改动本示例没有实现。

> 这是 PR 对话区的一条普通评论，不是 GitHub Review 的行内代码注释；也没有集成 GitLab / 其他代码托管。

### 6.2 SARIF（best effort）

- `gate --quiet` 成功写出 `.autoatlas/assessment.sarif`（与 `assess` 相同产物）；步骤 2 先删旧文件，只有该次运行产物存在时
  才调用 `github/codeql-action/upload-sarif@v3`（`hashFiles(...) != ''` 守卫），`sarif_file` 指向该文件，`category: autoatlas`。
- 需要 `security-events: write`；公开仓库一般可用 code scanning，**私有仓库是否需要 GitHub Code Security 取决于套餐**；
  GHES 的可用性与字段要求另计。以 GitHub 当前文档为准；`@v3` 只是示例版本，不是永久保证。
- 上传失败（权限、套餐、SARIF 校验等）只会让该步骤红一下，**不影响 job 最终结论**：门禁结论看 gate，代码扫描面板是附加展示。
- 上传成功与否**未验证**；SARIF 本身只做过结构校验（`runs[0].tool.driver.name = "AutoAtlas"`、
  每条 result 带 `ruleId` / `locations` / `message`）。

---

## 7. 安全边界与常见坑（务必读）

1. **不要改成 `pull_request_target` 来获得写权限再 checkout / 运行 PR 代码。**
   `pull_request_target` 在 base 仓库上下文运行，能拿到可写 `GITHUB_TOKEN` 和 secrets；一旦 checkout 了 PR 的
   head 并执行其中代码（构建脚本、`quality.yaml` 里的命令、任意脚本），就是把写权限交给不受信任的 PR——经典的
   "pwn request"。本示例使用 `pull_request`（fork PR 默认只读），并在安全上按不可信输入对待 PR 内容。
2. **fork / Dependabot PR 的 token 通常只读**：即使 job 里写了 `pull-requests: write` / `security-events: write`，
   GitHub 也会把它们降为只读。于是 `gh pr comment` 可能 403、`upload-sarif` 可能失败——这正是两步
   `continue-on-error: true` 的原因；**gate 仍会正确失败**。不要用弱化权限或换事件来「修」它。
   若确实需要在 fork PR 上评论 / 上报：常见做法是另建由 `workflow_run` 触发的特权工作流（在默认分支定义、
   不 checkout / 执行不可信 PR 代码，只读取受控产物并做最小化校验），或使用权限受限的 GitHub App token。
   这两种方案都**不在本示例内、未实现、未实测**；请独立做威胁建模。
3. **同仓库 Bot 分支的 job 有写 token。** 本示例只执行固定 `@ref` 上的 AutoAtlas Action 源码（`cargo build` 构建的是
   Action 自己的代码），并运行默认的 `gate --quiet`——它是静态评估，**默认不执行仓库里的 `commands`**。
   不要在本 job 里追加 `--run-commands`（会执行 PR 的 `quality.yaml` 配置的外部命令，相当于在持有写 token 的
   环境里跑不可信代码），也不要顺手加 `npm test` / `make` 之类的 PR 构建步骤。若需要，单独做成无写权限的 job。
4. **PR 可以改自己的被检规则。** gate 读取 PR 检出的 `.autoatlas/quality.yaml`；若 `.autoatlas/baseline.json` 被跟踪，
   也会生效。一个想蒙混过关的 PR 可以改规则 / 冻结自己的 findings，或者改 `.github/workflows/` 里的本工作流。
   本示例不修这个问题：请用分支保护 + CODEOWNERS 保护 `.github/workflows/`、`.autoatlas/quality.yaml`、baseline，
   要求人工复核；也可以把 `args` 改成 `gate --no-baseline --quiet`（是否使用 baseline 由你决定，本示例未启用）。
   Bot 的写入面越小越好；只给可信的 App 安装必要仓库权限。
5. **Bot 类型只是路由，不是安全证明。** 它可被账号配置 / 被攻陷 / 误配绕过，也漏掉「人类用 AI 写」的 PR；
   不能替代人工 review、分支保护、受限的 token 以及供应链固定（action 用 commit SHA 更稳）。
6. **required check 提醒**：本 job 对非 Bot PR 是 `skipped`（GitHub 通常把跳过的 required check 视为通过），
   所以它**不能**作为覆盖全部 PR 的唯一 required check；常规 `gate` 仍需单独对所有 PR 运行。

---

## 8. 验证状态与未验证项

**本地已验证（Windows / Python 3.11.5 / PyYAML 6.0）**：

- `yaml.safe_load` 解析 `examples/workflows/ai-pr-guardian.yml` 成功（注意：YAML 1.1 会把顶层 `on` 读成布尔键 `True`，
  脚本里用 `d.get("on", d.get(True))` 取；GitHub 自己按 YAML 1.2 语义理解 `on`）。
- 结构断言通过：`name`、`on.pull_request`、job `if: github.event.pull_request.user.type == 'Bot'`、
  job `permissions` 恰为 `contents: read` / `pull-requests: write` / `security-events: write`、顶层仅 `contents: read`、
  7 个 step 的顺序、checkout 的 `ref` 与 `persist-credentials: false`、gate 的 `continue-on-error: true` 与
  `args: gate --quiet`、`upload-sarif@v3` 的 `always() && hashFiles(...)` 与 `continue-on-error: true`、
  评论生成 / 发布两步的 `continue-on-error: true`、评论步的 `GH_TOKEN: ${{ github.token }}`、
  最后一步 `if: always()` 且含 `exit 1`、注释中的未实测声明存在。
- **未做**：没有在 GitHub 托管 runner 上运行；没有执行 AutoAtlas Action 的构建 / `gate`；没有调用 `gh pr comment`；
  没有真正上传 SARIF；没有验证 fork / Dependabot 的 token 降级、branch protection、required check、concurrency、
  `upload-sarif` 的套餐要求；没有跑 `actionlint`；评论生成用的 bash 片段未在本机独立执行（本机无 bash 环境），
  仅人工审阅了脚本逻辑。**这些全部标注为 ⚠ 未实测。**

**发布状态**：源码公开在 <https://github.com/APImonO/AutoAtlas>（tag `v0.3.0-preview`），示例已指向 `APImonO/AutoAtlas@v0.3.0-preview`；但 Action 在 GitHub 托管 runner 上的构建/运行仍未验证，若 fork/改名请改用你自己的 `owner/repo@ref`。本仓库自带的 `.github/workflows/ci.yml` 三个 job 已在 GitHub-hosted runner 通过（run 53309284153，commit a886f34；`build-test` ubuntu 290 / 1m28s，`windows-smoke` windows 291 / 2m46s，`docs-check` 5/5 / 5s），但它不调用本示例或 `action.yml`。详见
[`docs/CI_AND_IDE.md`](CI_AND_IDE.md) 的状态声明与 §12 的未验证项。

---

## 9. 相关文档

- [`examples/workflows/ai-pr-guardian.yml`](../examples/workflows/ai-pr-guardian.yml) —— 本文对应的 workflow 示例
- [`action.yml`](../action.yml) —— 复用的 composite Action「AutoAtlas Gate」（输入 `path` / `args`；每次从源码构建）
- [`docs/CI_AND_IDE.md`](CI_AND_IDE.md) —— 常规 CI / Action / SARIF 上传 / required check / MCP / IDE 接入（§13 是 Guardian 速查）
- [`README.md`](../README.md) —— 5 分钟快速开始（`atlas audit .` / `atlas badge`）与完整 CLI / Studio 说明
- [`docs/QUALITY_GATES.md`](QUALITY_GATES.md) —— `verification.strict`、Gate 退出码 0/1/2 的真值表与限制
