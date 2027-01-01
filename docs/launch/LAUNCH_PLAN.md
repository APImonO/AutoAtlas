# AutoAtlas 发布与宣发方案（v0.3.0-preview）

> 来源：根目录 `plan.md`（「爆款化实施计划：保留全部功能，先做入口层」）+ 本轮 GitHub 发布。
> 原则：**只宣传已实测的事实**；未验证项在物料中明确标注。本文件是方案与物料索引；外部社区发帖状态单独标注，不把“已准备”写成“已发布”。

## 1. 定位与一句话

- **一句话**：AutoAtlas 是 **AI 改代码的信任层**，也是语言无关的代码库编译器：`audit` 一条命令先给 verdict，`badge` 把结果变成可分享的图，`gate` 能把结果变成 CI 门禁。
- **对谁**：
  1. 用 Claude Code / Codex / Cursor 等 coding agent 的开发者 — 「agent 说改好了，你怎么证明？」
  2. 维护多语言仓库 / 多团队边界的平台与架构工程师 — import 级依赖图、循环、边界、计划哈希。
  3. 想给 AI PR 加一道便宜门禁的开源维护者 — AI-PR Guardian 模板。
- **不是什么**：不是另一个 LLM、不是自动修一切的黑盒、不是安全沙箱、不是 Sonar/Semgrep 替代品。它是 **agent-agnostic 的验证与门禁层**。

## 2. 首发资产（本轮已落地）

| 资产 | 位置 | 状态 |
|---|---|---|
| 源码仓库 | <https://github.com/APImonO/AutoAtlas> | 公开（Apache-2.0） |
| 分发仓库 | <https://github.com/APImonO/AutoAtlas-releases> | 公开；GitHub Release `v0.3.0-preview` 附件（CLI / Studio zip + SHA256） |
| 5 分钟首屏 | `README.md`：`audit` → `badge` → 分层叙事 | 已改；旧内容保留 |
| 零配置入口 | `atlas audit [PATH] [--json]` | 已测：demo BLOCKED exit1 / clean PASS exit0 |
| 可分享产物 | `atlas badge [PATH] [--out] [--from-json <file|->]` | 已测：1405 B SVG、同输入同 SHA256 |
| AI PR 门禁模板 | `examples/workflows/ai-pr-guardian.yml` + `docs/AI_PR_GUARDIAN.md` | YAML 本地解析 + 文档；**⚠ 未在 GitHub runner 实测** |
| 英文/中文帖稿 | `docs/launch/POST_EN.md` / `POST_ZH.md` | 已准备，**未自动发到社区** |
| 短帖/动态文案 | `docs/launch/SHORT_POSTS.md` | 已准备；可按渠道改写 |
| 演示脚本 | `docs/launch/DEMO_SCRIPT.md` | 可本地复现的 5 分钟流程 |
| 信任基准数据 | `docs/TRUST_BENCHMARKS.md` | 已整理的本地实测证据（非第三方 benchmark） |

## 3. 核心叙事（按 plan.md 的分层）

1. **入口层（先被看到）**：陌生人先跑 `atlas audit .`，零配置得到质量护照；`atlas badge` 生成可发到 README/PR 的 SVG。
2. **护城河层（让人觉得“别家没有”）**：
   - `verification.strict: true`：required 命令证据未测 → **UNKNOWN，不是 PASS**；
   - Auto Rewrite 的 **Trust Guard**：agent 改 policy/baseline/structure-policy、越界、超预算都不能拿 `passed`；`--sarif` 输入在 agent 运行前内存快照，改报告不能弱化 gate；
   - Studio `baseHash` 409 保存冲突 + 写前备份/history/restore；
   - 计划 `planHash`/`baseCommit` 不可变归档；`atlas link` managed block。
3. **深度层（留存，后置）**：Studio 桌面、rewrite 对话框、MCP 10 工具；**按 plan.md，桌面安装包/单实例/原生选目录属于 Phase 2，本轮不宣传为已完成**。

## 4. 渠道与节奏

> 目标不是刷屏，而是用“**可验证的演示 + 诚实边界**”换高质量反馈。每帖只发一次，按社区规则调整标题/长度，不群发垃圾。

### Day 0（本轮可做）
- GitHub：两个公开仓库 + `v0.3.0-preview` Release；README 顶部徽章、下载链接、licence；repo description + topics。
- 分发仓库：zip / `SHA256SUMS.txt` / `manifest.json` / `latest.json` / 校验脚本。
- 团队/朋友内部预览：发 `SHORT_POSTS.md` 的短版；邀请 3–5 个真实反馈（不要求 star）。

### Day 1–2（技术社区）
- **Show HN**（英文，`POST_EN.md`）：标题强调 “trust layer for AI code changes”；正文给 1 条可复制 demo、已验证/未验证、限制。
- **Reddit**：r/rust（侧重 Rust 架构/实现）/ r/programming（更侧重 “AI code review/gate” 话题，遵守各版 self-promo 规则），用英文帖稿改短。
- **Lobsters**（如果符合主题）或 Rust 周报投稿（发现栏）。
- **中文**：V2EX（分享创造节点）、掘金、知乎想法/文章（`POST_ZH.md`，按平台拆短）、公众号（长文）。
- **B 站动态 / 小红书**（短版；只发一次，不刷链接；平台不允许外链时用仓库名引导）。本会话可用 bili 工具时按其权限/主人确认规则执行；**无凭据的渠道只在方案中列为待发**。

### Day 3–7（证据驱动第二轮，不重复首帖）
- 发布 `docs/TRUST_BENCHMARKS.md` 的数据解读：281 本地测试、strict gate 真值表、Trust Guard 篡改实测、file 409 实测；明确「非第三方 benchmark、无真实 LLM E2E」。
- 用真实 issue/反馈驱动一篇 "What we learned from trying to make AI PRs prove their diff"；只写真实发生的事。
- 如拿到用户提供的真实 agent CLI，再做 T1-3 的真实 agent 录制（plan.md）；没有就继续标 ⚠。

## 5. 每篇物料必须带的诚实边界

- **v0.3.0-preview**：Windows x64 预构建；未签名；无安装器/自动更新/单实例；桌面版需传项目路径。
- **无内置 LLM**：`rewrite` 需自带外部 agent CLI；真实 Claude Code/Codex 等未实测（用 Node 假 agent 测）。
- **本仓库 CI workflow 已在 GitHub-hosted `ubuntu-latest` 实测通过（run 53087828484）；AI-PR Guardian / `action.yml` 消费方示例仍未在真实 PR 实测**；源码公开后示例已指向 `APImonO/AutoAtlas@v0.3.0-preview`（若 fork/改名改自己的 `owner/repo@ref`；首次使用先在测试 PR 验证）。
- **MCP 未在真实客户端实测**（仅 raw stdio）。
- **无强沙箱、无 git/PR 自动化、无 token/成本预算、无 coverage/mutation**；strict 默认 false（兼容旧行为，需显式开启）。
- **许可证 Apache-2.0**；第三方依赖各自许可；不是法律意见。
- **不发假数据、不买 star、不伪造“某某公司采用”**；只引用 `docs/TRUST_BENCHMARKS.md` 的本地实测与可复现命令。

## 6. 成功信号（看质量，不刷量）

- 自然 star / fork / download（来自 GitHub traffic，不买）。
- 有效的 issue / 讨论：真实仓库跑 `audit` 的 bug、误报、语言支持请求、CI 反馈。
- 从 README → Release → downloads 的转化；外链点击。
- 至少 3 个外部用户实际跑的反馈；没有就如实记录“尚无外部反馈”。

## 7. 发帖执行清单（人工/有凭据时）

- [ ] 选择渠道，按该社区规则改写标题/长度（`POST_EN.md` / `POST_ZH.md` / `SHORT_POSTS.md`）。
- [ ] 核对所有链接可访问：源码、releases、release tag、README、AI_PR_GUARDIAN。
- [ ] 贴出前 30 分钟自测：`git clone` 或 Release 下载后按 `DEMO_SCRIPT.md` 跑通。
- [ ] 发布后 24h 内回复评论（诚实回答；不与人争）；记录反馈到 issue。
- [ ] 不删除批评；有 bug 就修并更新 release 说明。
- [ ] 不在多个不相关群/帖重复粘贴同一广告。

### 执行状态（2026-12-31，本会话实际结果）

- **GitHub 源码**：<https://github.com/APImonO/AutoAtlas> 已公开（`main`，tag `v0.3.0-preview`；许可证 **Apache-2.0**；描述/主页/topics 已设）。
- **GitHub 分发**：<https://github.com/APImonO/AutoAtlas-releases> 已公开；Release <https://github.com/APImonO/AutoAtlas-releases/releases/tag/v0.3.0-preview> 已发布并标为 prerelease；两个 zip 附件的 GitHub digest 与本地 `SHA256SUMS.txt`/manifest 一致（2027-01-01 刷新：CLI `fe169f95…6e518da0` / 3,260,659 B、Studio `8b521b89…74fbf` / 14,592,764 B；均含 bundled `ui/`；另附 SHA256SUMS/manifest/RELEASE_NOTES）。
- **release 已刷新（2027-01-01 上午）**：`v0.3.0-preview` 现为 **281-test / f05b15c**（含 C Studio UI + Change Proof MVP + bundled `ui/`）；CLI zip 3,502,342 B / `2a351490…0734f1d`、Studio zip 15,940,115 B / `497e01a4…26c41c9`；5 附件 SHA256SUMS/manifest/RELEASE_NOTES 已上传；含 evidence / B1–B4 / C1–C4 Studio UI / proof / installer（离线 90 checks、在线实测）。
- **已落在仓库的物料**：README 首屏/徽章/下载链接/许可证、`LICENSE`（源码+分发+zip 内 `LICENSE.txt`）、`docs/launch/*`、`docs/TRUST_BENCHMARKS.md`、`AI-PR Guardian` 指向真实 tag、分发仓库校验脚本/Release notes/manifest/latest。
- **⚠ CI workflow 未上传**：`gh` token 缺 `workflow` scope，`.github/workflows/ci.yml` 的 push 被 GitHub 拒绝；本文件/仓库保留了本地副本，源码仓库其余内容已推送。需要 `gh auth refresh -h github.com -s workflow` 授权后补推此文件（或通过网页添加）。因此托管 runner 上的自测 CI 仍未跑。
- **B 站动态未发出**：调用 `bili_post` 返回「没发动态：上一条评论被 B站设成了仅自己可见，写操作暂停到 00:16:30」——工具拒绝，未发布、不重试；不伪造已发。
- **未做的外部渠道**：Show HN / Reddit / Lobsters / V2EX / 掘金 / 知乎 / 公众号 / X 等均**未实际提交**（需对应账号与更细的社区规则确认）；帖稿已准备（`POST_EN.md` / `POST_ZH.md` / `SHORT_POSTS.md`）。不将“已写稿”写成“已发布”。
