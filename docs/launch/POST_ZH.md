# 中文发布稿（V2EX / 掘金 / 知乎 / 公众号）

> 发布前请按各平台规则改写，不重复群发；建议标题不要用“颠覆/最强”等无法证明的词。

## 标题备选

- AI 改完代码，怎么证明能合并？我做了 AutoAtlas：一条命令的「AI 改代码信任层」
- 给 AI PR 多加一道门：AutoAtlas 开源，Rust 写的语言无关代码库编译器
- 不只跑 lint：AutoAtlas 想让 AI 的 diff 有图可依、有据可查

## 正文（长版）

用 coding agent 之后，我最不踏实的不是「它写不出来」，而是「它写完说好了，我怎么知道」——改动会不会碰到没看过的边界？它有没有顺手把质量门禁调松？测试到底是跑了还是只是静态扫描没报错？

所以我做了 **AutoAtlas**：一个 Rust 写的、语言无关的「AI 改代码信任层」。它不内置模型，也不跟 agent 抢活，而是给人和 AI 的改动提供三件事：**图、证据、门禁**。

### 先给你看结果（不需要配置）

```powershell
atlas audit .
```

一条命令输出类似：

```
AutoAtlas Audit — polyglot-demo
Verdict: BLOCKED
blocking: 8  advisory: 1  cycles: 4  boundary: 4  unresolved: 0  languages: 4
```

退出码与 gate 一致：`0` 通过 / `1` BLOCKED 或 UNKNOWN / `2` 错误。`--json` 输出可接 CI 的紧凑 JSON。

想发到 README 或 PR？`atlas badge . --out badge.svg` 生成确定性的 SVG 徽章（同一输入字节稳定）；它还接受 `atlas audit --json` 的结果。

### 它和“再跑一遍 lint”有什么不同

1. **有图**：7 个语言 family 的 import 级分析（TS/JS、Python、Java/Kotlin、C/C++、Go、Rust、C#），循环依赖、架构边界策略（forbid/allow/lock）等。
2. **有证据**：`verification.strict: true` + `--run-commands` 时，required 命令没执行/没配置 → **UNKNOWN**（不是默认 PASS）；静态扫描干净不等于通过。`passport` 会写出 required/executed/missing 证据。
3. **可验证的改写闭环**：`atlas rewrite . --agent-cmd "<你的 agent>"` 是 agent-agnostic 的：Gate → Fix Prompt → 你的 agent → 重验 → 有限重试。默认在隔离副本里跑；`--in-place` 先快照、失败回滚。Trust Guard 会拒绝 policy/baseline/structure-policy 被改、SCOPE 越界、超预算的「通过」。`--sarif` 输入在 agent 启动前快照，agent 改原报告或副本也弱化不了 gate。
4. **Studio**：浏览器 Studio（`atlas studio . --open`，5 个内置 ui 文件，中/英双语，C 面板三步审批：审阅→保存并应用→批准运行）；可选 Tauri 桌面壳。含结构画布/计划哈希归档、Prompt、文件编辑（hash 乐观锁 409、覆盖前备份/历史恢复、查找替换）、执行改写。
5. **入口以外**：`atlas link` 写 AGENTS.md/CLAUDE.md/Cursor managed block；MCP stdio 10 个工具；AI-PR Guardian 模板专门给 Bot 开的 PR 多加一道 gate（上传 SARIF + 评论 + 失败仍红）。

### 诚实边界（重要）

- **预览版 v0.3.0-preview**，Windows x64；未签名、无 MSI/NSIS；提供 PowerShell 一键安装：Lite 约 3.5MB（CLI + 浏览器 Studio，无 WebView2）或 Full 约 19.4MB（含桌面壳）；可选 `-AutoUpdate` 每日任务自动更新（默认关闭）；桌面版启动时要传项目路径。
- **无内置 LLM**：rewrite 要自带外部 agent CLI。真实 Claude Code/Codex 等**未实测**；测试用 Node 假 agent。
- 本仓库自带 CI 三个 job 已在 GitHub-hosted runner 全部通过（run 53312817758，commit ff2f09b）：`build-test` ubuntu-latest 1m39s / **290 passed**（27 suites）；`windows-smoke` windows-latest 3m26s / **291 passed**（27 suites）+ demo analyze/assess/gate 合约；`docs-check` 6s / **PASS 5/5**。但 `action.yml` 消费方 Action 与 AI-PR Guardian workflow **未在 GitHub 托管 runner 实测**；macOS runner、fork PR、SARIF upload / code scanning 也未测；MCP 只在原始 stdio 测试，未在真实客户端实测。
- 无强沙箱、无 git/PR 自动化、无 token/成本预算；coverage/mutation 未内建。
- 默认 legacy 行为仍是 `strict:false`（要显式开 strict）；291 个本地测试通过（Windows），不代表真实仓库零误报。
- **Apache-2.0**（Apache License 2.0）；第三方依赖各自许可。

### 怎么看 / 怎么试

- 源码与完整文档：<https://github.com/APImonO/AutoAtlas>
- Windows 预览下载（CLI + Studio zip + SHA-256 校验）：<https://github.com/APImonO/AutoAtlas-releases/releases>
- 5 分钟开始：README 顶部 `atlas audit .` → `atlas badge` → `atlas studio . --open` → Guardian
- 给 Bot PR 加门禁的模板：`examples/workflows/ai-pr-guardian.yml`（⚠ 未托管 runner 实测）

如果你在用 coding agent 做多语言仓库，我最想听两个反馈：
1. 你会在 CI 里放 `atlas gate` 吗？最怕它误报什么？
2. `atlas audit` 的结果里，你还缺哪一项证据才敢合并？

欢迎 issue/讨论；不要求 star，真实 bug 更有价值。
