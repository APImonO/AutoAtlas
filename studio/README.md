# Atlas Studio — 图形化结构重做工作台

> 用 **JetBrains New UI（Dark）** 的质感，在架构图上直接做结构重做：选模块 → 禁止 / 允许依赖 → 拖文件 → 提取 / 重命名 / 锁定 → **编译计划** → 看任务 DAG 与 Prompt。
> 也可以从文件树 / 文件 chip / `Ctrl+P` 打开真实源文件，在可编辑代码标签里手动修改并按 `Ctrl+S` 保存；通过 Tauri 桌面壳启动时使用自绘标题栏（最小化 / 最大化 / 关闭 / 拖拽 / 双击最大化）。
> task-10（v0.3.0）：六组菜单（含仅桌面的「窗口」）、键盘可达；左右边栏可拖拽调宽并记忆；所有对话框与快速打开浮窗都能拖标题栏移动、边界 clamp、双击复位。
> task-18：在 Prompt 标签头 / 「构建」菜单加入 **执行改写（Auto Rewrite）** → `#dlg-rewrite` 对话框（agent 命令、隔离 / 原位、maxAttempts、runCommands）→ 同步 `POST /api/rewrite` → 状态徽标 / attempts / changedFiles / policyViolations / summary 结果面板。
> task-23：编辑器保存带 `baseHash`；磁盘被外部改动 → **409 冲突对话框**（取消保留本地编辑 / 重新载入磁盘版本 / 用我的内容覆盖）；保存成功更新 `savedHash` 并提示备份；文件工具栏 **历史版本** → 列表 + 恢复（恢复前确认、当前版本先备份）。
> task-27：文件编辑器 **当前文件查找 / 替换** — `Ctrl+F` / `Ctrl+H` / 工具栏「查找」→ `#file-find`（字面量、大小写开关、`1 / N` 计数、↑↓ 循环、替换当前 / 全部替换、Esc/Enter）；只改当前 doc（dirty/保存/冲突/历史均兼容）。
> task-33（plan v3 B1/B2）：接入只读 `GET /api/evidence` → 画布模块卡片 **审计徽标** `.mc-ev-badge`（blocked/advisory/pass/unknown/not_run + finding 数，文字 + 图标 + title/aria-label）；选中模块后右侧 Inspector **可折叠审计证据链** `#evidence-section`（module → finding → evidence 事件字段、gaps、前后对比/人审「未记录（not recorded）」空态、未匹配/失败/未知状态）。不跑 commands/agent，不编造证据/diff。
> 零外部依赖、零构建、零 CDN：纯 HTML + CSS + ES2020 + 内联 SVG 图标。

![Atlas Studio 概览（1280×800，真实 Rust 服务端 + polyglot-demo 数据）](screenshots/01-overview-1280x800.png)

| 文件 | 作用 |
|---|---|
| [`index.html`](index.html) | 应用骨架（标题栏 + 桌面窗口按钮 / 菜单 / 工具栏 / 左右工具窗栏 / Project / 编辑器（画布、只读 YAML/JSON、Prompt、可编辑文件）/ 右 Inspector / Problems / 状态栏）、`<symbol>` SVG 图标库（含 `i-history`）、原生 `<dialog>`（重命名、提取、未保存确认、帮助、关于、执行改写 `#dlg-rewrite`、**保存冲突 `#dlg-conflict`**、**历史版本 `#dlg-history`**、**当前文件查找/替换条 `#file-find`**（`find-input` / `find-replace` / `find-count` / `find-prev` / `find-next` / `find-case` / `find-close` / `find-replace-one` / `find-replace-all` / `find-msg`））、**审计徽标 `.mc-ev-badge`**、**右侧审计证据链 `#evidence-section`**（`.ev-status-badge` / `.ev-finding-row` / `.ev-finding-body` / `.ev-event` / `.ev-fields` / `.ev-gap` / `.ev-notrecorded` / `.ev-unmatched` / `.ev-unavailable`）、快速打开浮层 `#quick-open`、boot 画面 |
| [`style.css`](style.css) | 全部设计 token 与组件样式（JetBrains New UI 暗色，无外部字体、无图片资源）；§17 文件编辑器 / 快速打开 / Tauri 窗口 chrome；§18 task-10 菜单栏 / 分隔条 / 浮窗拖动 / 关于对话框；§19 task-18 执行改写对话框 / 进度 / 结果面板；§20 **task-23 冲突对话框 / 历史版本列表**；§21 **task-27 查找 / 替换条**（含 `.file-find-hit` 当前匹配高亮底块）；§22 **task-33 审计证据链 / 模块审计徽标**（`.mc-ev-badge` / `.ev-*`） |
| [`app.js`](app.js) | 状态与派生图、SVG 依赖路由、全部交互、编译器调用、`/api/file` 文件读写与脏状态、`Ctrl+P` 快速打开、`window.__TAURI__` 窗口控制 / 拖拽、task-10 菜单动作（编辑器 undo/redo、关闭 tab、窗口菜单）/ 面板宽度 + 树展开 localStorage / 浮窗拖动 clamp、task-18 Auto Rewrite、**task-23 `savedHash` / `baseHash` 保存 / 409 冲突处理（`openConflictDialog` / `applyConflictReload` / `resolveConflictOverwrite`）/ `openHistoryDialog` / `loadHistory` / `restoreHistorySelection`**、**task-27 `findState` / `computeFindMatches` / `openFindBar` / `closeFindBar` / `findStep` / `findReplaceCurrent` / `findReplaceAll` / `findUpdateHit` / `bindFindUi`**、**task-33 evidence 投影（`state.evidence` / `getEvidenceIndex` / `matchEvidenceModule` / `evidenceBadgeInfo` / `evidenceInspectorHtml` / `evidenceEventHtml` / `evidenceGapsHtml` / `evidenceCompareHtml` / `loadEvidence` / `refreshEvidenceUI` / `evidenceUi`）**、离线回退、键盘 / 菜单 / 可访问性辅助 |
| [`demo-state.js`](demo-state.js) | 离线演示数据（`examples/polyglot-demo` 的真实 `project.map.json` / `assessment.json` / `quality.yaml`）＋浏览器端 `compile` mock；暴露 `window.ATLAS_DEMO = { state, compile, meta }`。离线时**不**读写真实源码 |
| [`screenshots/`](screenshots) | 实拍图 01–30（01–14 保留；15–18 task-10；19–23 task-18；24–27 task-23；28 task-27 查找/替换条；**29–30 task-33：真实 `/api/evidence` 的模块审计徽标 + Inspector 证据链（折叠概览 / 展开 evidence 字段）**，见文末“验证与截图”） |
| `README.md` | 本文件：API 契约、操作方式、设计 token、独立打开方式、桌面版行为、限制 |

---

## 1. 运行方式

### 1.1 真实引擎（推荐）

```powershell
# 仓库根目录；PATH 里带 Cargo 时同 README 的构建步骤
.\target\release\atlas.exe studio examples\polyglot-demo --port 4317
# 打开 http://127.0.0.1:4317/
```

`atlas studio [PATH] --port <PORT>` 会：

- 在本机起一个 std-only HTTP 服务（`src/studio.rs`），从 `studio/` 目录读取静态文件（可用 `AUTOATLAS_STUDIO_DIR` 覆盖）；
- `GET /api/state` 返回当前仓库 `{ repo, projectMap, assessment, config }`；
- `POST /api/compile` 把待确认 ops 交给 `src/structure.rs` 编译为任务与 Prompt；
- `GET /api/file?path=…` / `POST /api/file` 读取 / 原子写回仓库内的 UTF-8 文本文件（§2.4，供可编辑文件标签使用）。

> 用真实服务编译会把任务 / Prompt 产物写入目标仓库的 `.autoatlas/`（服务端现有行为）；在编辑器里 `Ctrl`+`S` / 「保存」会**真实写回源文件**（POST /api/file）。**本次前端开发与截图用的是 `examples/polyglot-demo` 的临时副本**，没有用仓库内示例目录做写入测试。
>
> 桌面版（Tauri v2）由 `desktop/` 壳启动同一个本地 HTTP server 并加载 `http://127.0.0.1:<port>/`，设置 `app.withGlobalTauri: true`、`decorations=false`；本前端检测到 `window.__TAURI__.window.getCurrentWindow` 后自动进入桌面模式（§3 桌面版窗口行为）。

### 1.2 独立打开（离线演示）

直接双击 `studio/index.html`（`file://`），或用任意静态服务器托管 `studio/` 目录：

- 不请求 `/api/*`（`file://` 下直接跳过；HTTP 下请求失败、非 JSON、无 `projectMap` 时也会回退）；
- 使用 `demo-state.js` 里的真实 polyglot-demo 数据（15 模块 / 18 个 `projectMap.files` 条目（`stats.filesScanned` 为 19）/ 4 语言 / 9 findings）；
- “编译计划”改由浏览器端 `mock compile` 生成 **同形状** 的 `{ plan, prompts }`（300 ms 的假延迟用来看 loading 态），并在结果上明确标注 **离线模拟**；
- 回退时标题栏 chip 变琥珀色「离线演示」；若是 HTTP 下请求失败，另会弹出 warn toast 说明原因（连接错误写在 chip 的 tooltip 里）。`/api/compile` 失败 **不会** 偷偷回退 mock：保留上一次计划并显示错误横幅，由用户重试。
- **离线不能编辑真实文件**：没有 `/api/file`。文件树 / 文件 chip / `Ctrl+P` 仍然能打开文件标签并列出文件，但标签内显示「离线演示：无法打开源文件」的说明态，不创建 textarea、不显示假内容、也不写入任何东西。真实读写请用 `atlas studio` / 桌面版。

要求：现代常青浏览器（用了原生 `<dialog>`、`ResizeObserver`、`:focus-visible`、`DataTransfer`）。已在 **Edge（Chromium，headless）** 实测 1280×800、1440×900、1920×1080；Firefox / Safari 未实测。应用最小尺寸 1200×680（更小的窗口走页面滚动），验收目标为 **1280×800 及以上**。

---

## 2. 后端契约（UI 实际消费的字段）

### 2.1 `GET /api/state`

```jsonc
{
  "repo": "polyglot-demo",
  "projectMap": { "modules": [], "files": [], "stats": {}, "repoName": "…", "commit": null /* … */ },
  "assessment": { "verdict": "BLOCKED", "blockingCount": 8, "advisoryCount": 1, "findings": [], "metrics": {}, "provenance": { "version": "0.2.1" } /* … */ },
  "config": { "schemaVersion": "0.2", "profile": "universal", "exclude": [], "thresholds": {}, "architecture": { "boundaries": [] }, "gates": {} }
}
```

| 来源 | UI 使用 |
|---|---|
| `repo` / `projectMap.repoName` / `commit` | 标题栏项目名、`working tree` / commit chip、Project 树根、状态栏、导出快照 |
| `projectMap.modules[]` | `path`、`name`、`files[]`、`loc`、`fanIn`、`fanOut` → 模块卡片、度量区、树压紧后的分区 |
| `projectMap.files[]` | `path`、`language`、`module`、`isTest`、`imports[].{specifier,line,kind,resolved}` → 文件 chips、SVG 边、Project 树、finding 归因 |
| `assessment` | `verdict` / `blockingCount` / `advisoryCount`（门禁 chip、状态栏、概览）、`findings[]`（Problems / Inspector / 模块角标 / 违规边）、`metrics`（概览）、`provenance.version`（Atlas Engine 版本） |
| `config` | `quality.yaml` 标签页的只读 YAML 视图（schemaVersion / profile / exclude / thresholds / architecture.boundaries / gates） |

`assessment.gates` / `dimensions` / `unknowns` 虽在响应里，本版 UI **没有** 单独展示（Problems 与 Inspector 覆盖当前验收所需）；`projectMap.notes` 等也未展示。

**画布上的派生规则（前端计算，不是服务端契约）：**

- **模块边**：遍历 `files[].imports[]`，取有 `resolved` 且目标文件存在、目标模块 ≠ 来源模块的 import，按 `(fromModule → toModule)` 聚合；同模块内部 import 不计。边权 = import 数。
- **fanIn / fanOut**：直接显示 `projectMap.modules` 给出的值（不重算）。
- **finding ↔ 模块**：`finding.file` 所在模块是 primary；`fingerprint / message / evidence / title` 中出现的任意源文件路径所在模块都算“涉及”。卡片角标数字 = 涉及该模块的 findings 数；红色=含 blocking，黄色=仅 advisory。Inspector 中指向其它模块的 finding 标「关联」。
- **违规边着色**：某条 blocking finding 的涉及模块同时包含边的两端时——`ruleId === "boundary"` → 红色虚线；`ruleId === "cycles"` → 红色实线；其余依赖为灰色。选中模块后，其关联边加亮并显示 tag（循环 / 边界 / n 引用），不相关边淡出。
- **分区**：按模块路径第一段（`ts/`、`python/`、`java/`、`cpp/`，其它字母序）分列；列内顺序 = `projectMap.modules` 的顺序。列内边在栏间距的“轨”上正交走线（最多 2 条内轨 / 外侧 3 条）；跨分区边退化为卡片后方的三次曲线（见“限制”）。
- **卡片路径**：路径超过 21 字符时去掉该分区公共目录前缀（如 `java/src/main/`），让 `java/…/orders` 与 `kotlin/…/orders` 仍可区分；完整路径在 tooltip / Inspector 中。

### 2.2 `POST /api/compile`

请求 **只有** `ops`：

```json
{ "ops": [ { "type": "forbidEdge", "from": "ts/billing", "to": "ts/auth" } ] }
```

响应（UI 校验 `plan.tasks` 与 `prompts` 均为数组，否则显示格式错误）：

```jsonc
{
  "plan": {
    "schemaVersion": "0.2",
    "ops": [],
    "tasks": [{ "id": "T01", "title": "…", "goal": "…", "scope": ["…"], "dependsOn": [], "kind": "boundary" }],
    "warnings": ["…"],
    "summary": "1 task(s) from 1 op(s), 0 warning(s)"
  },
  "prompts": [{ "id": "T01", "title": "…", "prompt": "# AutoAtlas Task Card — T01 …", "scope": ["…"] }]
}
```

- UI 把 `plan.summary`、`tasks[].{id,title,kind,scope,dependsOn}`、`warnings[]` 全部展示在右侧「构建计划」；
- 点任务卡（或它悬停时出现的复制图标）→ 在当前编辑器打开 `T01 · Prompt` 标签：`prompts[].prompt` 原样显示（等宽、行号、软换行、轻量 Markdown 着色）并有「复制 Prompt」；
- `prompts` 中缺少某任务 → 明确提示「服务端没有返回这个任务的 Prompt」，不伪造；`plan.tasks` 为 0 → 显示空任务说明（例如只加了 `allowEdge` / `lockContract` 时）；
- 网络错误 / HTTP 非 2xx（优先取响应 `error` 字段）/ 超时 / 非法响应 → 切到「构建计划」显示红色错误横幅与「重试编译」，**保留上一次成功计划**（并标记可能过期）；
- 计划绑定编译请求那一刻的 `ops` 签名：之后新增 / 删除 / 撤销 / 清空任何待确认变更，或最近一次编译失败 → 计划立即标「已过期」：琥珀色横幅 + `构建计划` 计数变色 + `Architecture.atlas` 标签蓝点；重新编译成功后自动消失。

### 2.3 StudioOp（UI 只会发送下列字段）

| type | JSON（字段完全一致） | 手势 | 当前后端派生（UI 只展示返回结果） |
|---|---|---|---|
| `forbidEdge` | `{"type":"forbidEdge","from":"<module path>","to":"<module path>"}` | 选中模块 → 「禁止依赖」→ 点击目标模块；或右键模块 / 依赖连线 → 禁止 | 有现有 import → `boundary` 任务（scope 含两端文件）；没有则仅 warning |
| `allowEdge` | `{"type":"allowEdge","from":"…","to":"…"}` | 同上，「允许依赖」 | 只产生 policy warning，不生成代码任务 |
| `moveFile` | `{"type":"moveFile","file":"<file path>","toModule":"<module path>"}` | 展开模块 → 把文件 chip **拖到**另一模块卡片；或右键文件 chip →「移入其他模块…」→ 点目标 | `refactor` 任务，scope=[file] |
| `renameModule` | `{"type":"renameModule","from":"…","to":"…"}` | 选中模块 →「重命名…」/ `F2` → 对话框输入新路径 | `refactor` 任务，scope=模块全部文件 |
| `extractModule` | `{"type":"extractModule","module":"<new module path>","files":["…"]}` | 展开模块、勾选若干文件 →「提取为新模块…」→ 输入新路径 | `structure` 任务，scope=所选文件 |
| `lockContract` | `{"type":"lockContract","module":"…"}` | Inspector「锁定契约」；再点一次解除 | 写进不变量 / warning，不单独生成任务 |

**前端去重 / 冲突规则（只影响待确认列表里的 op 顺序与覆盖）：**

- 同一对 `forbidEdge`/`allowEdge`：同类型重复提交 → 提示已在列表；相反类型 → **原位替换**（待确认列表只保留一个方向性决定）。自环（from === to）禁止。
- `moveFile`：同一文件只有一个待移入目标；若它已在某个待提取 `extractModule` 中，会把它从该提取里拿出来；若提取因此为空则删除该提取。`moveFile` 追加到列表末尾。
- `extractModule`：所选文件会从其它待提取里剔除 / 从待移入里移除；新模块路径不能与现有模块或待提取 / 待重命名目标冲突（对话框内校验并给中文错误）。
- `renameModule`：每个 source 模块最多一条，原位更新；新路径不能是现有模块，也不能与其它待重命名 / 待提取目标撞。预填当前（或已有的）新路径。
- `lockContract`：toggle；重复点击会移除该 lock op。
- 其他：待确认项每行有 `×` 单删；`撤销` 弹出最后一笔（Ctrl+Z）；`清空` 清空全部。待确认变更只在内存与目标模型里，**源码不动**；重新载入（手动）会在有待确认项时先 `confirm`。

> 后端可能调整任务排序 / 文案；离线 mock 与 `src/structure.rs` 当前行为同步（见 §4）。

### 2.4 文件读写 / 冲突 / 历史 `GET /api/file` · `POST /api/file` · `GET /api/file/history` · `POST /api/file/restore`（task-23 增补）

**读取**——打开文件标签时（响应新增磁盘字节的 SHA-256 `hash`）：

```
GET /api/file?path=<encodeURIComponent(仓库相对路径)>
→ 200 { "path": "ts/billing/invoice.ts", "content": "…", "bytes": 290,
        "hash": "<sha256 hex of the file bytes>" }
```

**保存（带乐观并发 `baseHash`）**：

```
POST /api/file
{ "path": "ts/billing/invoice.ts", "content": "…", "baseHash": "<上一次读取 / 保存 / 重载拿到的 hash>" }
→ 200 { "ok": true, "path": "…", "bytes": 373, "hash": "<new sha256>",
        "backup": ".autoatlas/backups/files/ts/billing/invoice.ts/<timestamp>.bak" | null,
        "unchanged": false | true }
```

- UI 的 `FileDoc.savedHash` = 最后一次 `GET` / 成功保存 / 冲突重载 / 历史恢复拿到的 hash。**每次保存都带 `baseHash = savedHash`**（`newFileSaveBody`：有 hash 才加入字段；会话最初来自无 hash 的旧 stub / 旧后端时省略，兼容旧测试；真实后端 GET 总带 hash）。`baseHash` 是后端 `Option<String>`：不带时仍是旧的无检查保存（`write_file_value` 兼容旧调用 / curl）；Studio 编辑器的真实保存总是带。
- 成功响应：`savedContent = 这次发出的 content`、`savedHash = data.hash`、`bytes` 更新、`saving=false`、`saveError=''`。toast：`已保存 <path>（N B）`；有 `backup` → 追加 `· 上一版已备份`；`unchanged:true` → `· 内容与磁盘一致，未生成新备份`；若保存请求在途时又有新输入 → 仍 dirty 并提示「保存期间的新编辑仍未保存」。内容与磁盘完全相同时后端不产生新备份（`backup:null, unchanged:true`）。
- **备份**：后端每次真正改写前把旧字节写入 `.autoatlas/backups/files/<仓库相对路径>/<YYYYMMDD-HHMMSS>-<纳秒>-<序号>.bak`，每文件保留最近 **20** 个（按名称排序裁剪；文件名固定宽度 → 名称序 = 时间序）。旧版 `POST /api/file`（无 `baseHash`）仍会先备份再写。
- **HTTP 409 冲突**（`baseHash` 与当前磁盘 SHA-256 不符；磁盘未变、当前版本不写入备份）：
  ```
  { "error": "file changed on disk since it was last loaded: <path> — reload or overwrite",
    "code": "conflict", "path": "ts/billing/invoice.ts",
    "currentHash": "<当前磁盘 hash>", "currentContent": "<当前磁盘全文>", "bytes": 302 }
  ```
  UI 收到 409 且 body 有字符串 `currentHash` + `currentContent` → **不写盘、不丢本地编辑**，弹出 `#dlg-conflict`「磁盘文件已被外部修改」（原生 dialog，可拖 `.dlg-head`、clamp、双击复位；aria-labelledby/describedby）。显示 path、`本地保存所基于的 hash`（当前 `savedHash` 的短形式前 12 位 + `…`，完整值在 title）与 `磁盘当前 hash`（`currentHash` 同样）。对话框打开时初始焦点在「取消」。三个选择：
  - **取消 / × / Esc / 点遮罩** → 关闭对话框；本地 `content` 与 dirty 状态**原样保留**，`savedHash` 仍是旧值，磁盘不动；toast「已取消保存：本地编辑仍保留（未保存），磁盘未被写入。」并把焦点还给编辑器。再次保存会再次 409 → 再次弹出（不会静默覆盖）。
  - **重新载入磁盘版本** → 不请求网络：`content=currentContent`、`savedContent=currentContent`、`savedHash=currentHash`、`bytes` 更新、`error=''`、`saveError=''`、`saving=false`；dirty 清除、dirty dot 消失、保存按钮禁用、错误 banner 消失；光标/选区 clamp 到新内容长度、滚动位置保持（尽量不跳）；toast「已重新载入磁盘版本：本地未保存的编辑已被替换。」；焦点回编辑器。下一次保存的 `baseHash` = `currentHash`。
  - **用我的内容覆盖** → 用 409 返回的 `currentHash` 作为新 `baseHash`，把**当前编辑器内容**重发 `POST /api/file`（`create` 一次请求；按钮 busy、`aria-busy=true`、三个按钮 + × 禁用、覆盖按钮显示「正在覆盖保存…」；关闭/Esc/遮罩在 busy 中被阻止）。成功 → 走正常保存结果（`savedHash=data.hash`、`savedContent`、bytes、dirty 清除、saveError/banner 清空），toast `已保存 … · 上一版已备份 · 已覆盖磁盘上的外部版本`；焦点回编辑器。**若再次 409**：用新响应的 `currentHash/currentContent/bytes` 更新对话框（hash 显示与 title 更新）、错误区显示「磁盘文件再次发生了变化（新的冲突）…不会自动重试」，busy 清除、按钮恢复、仍停在该对话框；**不会循环自动重发**，必须用户再次选择。其它错误（400/500/网络）→ `#conflict-error`（role=alert）显示「覆盖保存失败：…；本地编辑仍保留在编辑器中，未写入磁盘；可重试。」，busy 清除、可重试或取消。
- **失败（非 2xx，且不是可解析的 409 冲突）**：JSON `error` 优先显示 → 文件工具栏下方红色 banner `保存失败：… 编辑内容仍保留在编辑器中，尚未写入磁盘。` + 「重试保存」+ error toast；`savedHash` 保持上一次成功值（重试仍用它作 `baseHash`）；若期间磁盘又被外部改动 → 重试会进 409 对话框。`doc.saving` / busy：保存请求在途时 `.ft-save` 禁用并显示 spinner「保存中…」，`saveFileDoc` 入口 `doc.saving` 守卫、工具栏 / 菜单 / Ctrl+S 重复触发都不会发第二个 POST。非 JSON / 缺 `ok:true` 也按失败处理。
- **历史版本** `GET /api/file/history?path=<rel>` → `200 { path, backups: [{ name, bytes, file }] }`（**newest first**；`name` 形如 `20261231-220813-000055433-00.bak`；`file` 是仓库相对路径 `.autoatlas/backups/files/<rel>/<name>`；无备份 → `backups: []`）。编辑器 toolbar 在 ready + `connection==='api'` 时显示小按钮 **`.ft-history`「历史版本」**（`data-action="file-history"`，`i-history`）→ `#dlg-history`（「历史版本 — invoice.ts」，原生 dialog + 拖动/clamp）：逐项显示 raw name、从 name 解析的本地时间 `YYYY-MM-DD HH:MM:SS`、`formatBytes(bytes)`、`file` 路径；`role=listbox` / `role=option` 的 `.hist-row`（`aria-selected`、`.is-selected`），点击或 `↑`/`↓`/`Home`/`End` 选择；初始无选中、「恢复此版本」(`#history-restore`) 禁用；选中后底部显示 `将恢复：<name>（恢复前会先备份当前版本）` 并启用按钮。加载中 spinner；空 → 「还没有历史备份…」；加载失败 → 列表内「无法读取历史版本：…」+ `#history-retry` 重试按钮；`#history-error`（role=alert）用于恢复失败。
- **恢复** `POST /api/file/restore { path, backup: "<name>" }` → 200 = 同保存响应（`ok,path,bytes,hash,backup,unchanged`）+ `restoredFrom`；后端先把**当前磁盘版本**备份，再写回所选旧版本（若所选内容与当前相同则 `unchanged:true, backup:null`，不产生新备份）。UI 的恢复流程：`#history-restore` → 若 `fileDocIsDirty(doc)` 先 `window.confirm('“<file>” 有未保存的本地编辑。恢复历史版本会丢弃这些未保存的修改（当前磁盘版本会先备份）。继续恢复吗？')`（取消 → 不发请求、dialog 保持、dirty 内容保留）→ busy（`aria-busy=true`、恢复按钮「正在恢复…」、取消/×/列表行禁用、Esc/遮罩被阻止）→ POST restore → 成功后**再 GET `/api/file?path=…`**（restore 响应不含 content）→ 用新 `content` 替换编辑器、`savedContent=content`、`savedHash=data.hash`、bytes、clean、`saveError=''`、选区 clamp、`rev += 1` → `renderAll` 重挂载 → 关闭历史 dialog、焦点编辑器、toast「已恢复历史版本 <name>（N B）；当前版本已先备份。」。恢复失败（POST 非 2xx / 网络错 / 后续 GET 失败）→ 留在历史 dialog，`#history-error` 显示 `恢复失败：…。编辑器内容仍保留，未写入磁盘。`，busy 清除，选中与列表保留，可重试；若 POST 成功但后续 GET 失败，磁盘已恢复但编辑器未更新（提示「恢复已写入，但重新读取失败：…」；此时 savedHash 仍是旧值，下次保存会 409 → 可重新载入磁盘版本）。取消 / × / Esc / 遮罩（非 busy）关闭历史 dialog 不发请求。`#dlg-history` 现也纳入 task-10 浮窗拖动集合（`.dlg-head`、clamp、双击复位）。
- UI 对 `GET` 取 `content`（字符串）、`bytes`、`hash`；对 `POST` 校验 `ok === true`，取 `hash` / `bytes` / `backup` / `unchanged`；路径始终用自己请求的 `doc.path`。请求路径用 `encodeURIComponent`（`/` → `%2F`）。
- 与后端的 **Host / Origin / Content-Type 校验兼容**（0.3.0 重建版）：同源 fetch 的 `Host` 是 `127.0.0.1:<port>`、`POST` 自动带同源 `Origin: http://127.0.0.1:<port>` 且 UI 显式设 `Content-Type: application/json`。被拒时展示后端返回的 `error`。
- 没有自动保存。同一文件只有一个 `fileDocs[path]` 文档（`content` / `savedContent` / `savedHash` / 游标 / 滚动 / 错误）；切换标签不会丢未保存内容。
- 后端约束（`src/studio.rs`）：仅仓库内**已存在**的 UTF-8 文本；单个文件 / 单次内容 ≤ **2 MB**；拒绝绝对路径、`..`、越出根目录、`.git/`、`node_modules/`（返回 4xx JSON error）；写入走同目录临时文件 + rename 原子替换；备份名只能 `.bak` 文件名、不允许路径分隔符 / `..`（restore 校验）；history / restore 路径沙箱同 `/api/file`。**不支持**通过此 API 新建、删除或重命名磁盘文件。
- 保存 / 恢复成功后**不会**自动重跑分析：画布 / Inspector 的 LOC、findings、`projectMap`、`assessment` 仍是载入时的快照（重新载入状态或 `atlas analyze` 才更新）；手动改代码也**不会**让已编译 plan / prompt 自动过期（它们仍对应最近一次 `POST /api/compile`）。

### 2.5 执行改写 `POST /api/rewrite`（task-18）

Studio 前端只调用同源 JSON 接口；整次请求**同步阻塞**到 rewrite 结束（可能数分钟），没有进度流，无法取消。同一 Studio 服务端同时只允许一个 Studio 触发的 rewrite（再次进入 → 409）。

**前端发送的 JSON（恰好这 5 个字段，camelCase；不发送未知字段）：**

```json
POST /api/rewrite
{
  "taskId": "T01",
  "agentCmd": "node \"C:/path/to/my-agent.cjs\"",
  "inPlace": false,
  "maxAttempts": 3,
  "runCommands": false
}
```

| 字段 | UI 行为 | 约束 / 说明 |
|---|---|---|
| `taskId` | 当前打开的 Prompt 标签的任务 id（只读显示，不可编辑） | 服务端要求 `.autoatlas/prompts/<taskId>.md` 已存在（先编译 → 打开任务）；`[A-Za-z0-9._-]` 1..96、首尾字母数字 |
| `agentCmd` | 必填输入框；`trim()` 后必须非空、≤ 4000 字符（否则前端阻止并报错） | 作为 **shell 字符串**执行（`--agent-cmd` 语义）；任务 Prompt 写入其 **stdin**；cwd = 本次运行的工作区（隔离 = run 的 workspace；原位 = 项目根）。后端还支持环境变量 `ATLAS_AGENT_CMD` / `AUTOATLAS_AGENT_CMD` 作为省略 `agentCmd` 时的回退；**本表单不发空命令**，要求显式填写。Studio 不内置 agent、不安装任何东西；示例 placeholder 只是占位（`my-agent --yes`），不代表已内置 / 已测某个真实 agent |
| `inPlace` | 单选：隔离运行（默认、推荐）或 直接改写原项目（`--in-place`） | `false`：在 `.autoatlas/runs/<runId>/workspace` 的副本中改并验证，源项目不动；`true`：运行前 snapshot，失败 / 违规 / 超预算会尝试自动回滚（`run.restored: true` 才代表回滚生效），**成功（passed）后的改写真写进源项目，需要人工检查**（UI 有显眼的红色 warning + 提交按钮变为「确认原位运行」；如存在 dirty 文件 tab 会直接阻止提交，不发请求） |
| `maxAttempts` | 数字输入框（`min=1 max=20 step=1`，默认 3）；前端校验是 1–20 整数 | 后端默认 3；每轮 attempt 后重新验证；耗尽 → `exhausted` |
| `runCommands` | 可选 checkbox（默认 false） | true = 验证通过后同时执行 `.autoatlas/quality.yaml` 里配置的外部验证命令；不勾选只跑 baseline 结构检查 |

**未暴露给 UI 的后端字段（保持后端默认，前端不发送）：** `timeoutSecs`（默认 600）、`maxTotalSeconds`（默认 1800）、`maxChangedFiles`（默认 50）、`noBaseline`（默认 false）、`allowOutOfScope`（默认 false）、`runId`（默认由服务端生成 `studio-<YYYYMMDD-HHMMSS>-<n>`）。后端 `RewriteRequest` 还接受这些字段（`src/studio.rs`），只是本表单不发。

**成功响应（HTTP 200；`exitCode` 可为 0 或 1——1 也代表一次已完成的运行）：**

```json
{ "completed": true, "exitCode": 0, "runId": "studio-20261231-213231-993900",
  "run": { /* 与 .autoatlas/runs/<runId>/run.json 相同 */ },
  "summary": "# AutoAtlas Rewrite Summary\n…" }
```

`run.status`：`passed` / `already_green` / `exhausted` / `violation` / `budget_exceeded` / `error`。结果面板读取并展示：

- `run.status`（徽标：`passed`/`already_green` 绿、`exhausted` 橙、`violation`/`budget_exceeded`/`error` 红）+ 中文说明；`resp.exitCode`（优先）/ `run.exitCode`；`run.attempts.length` / `run.maxAttempts`；`run.finalVerdict`、`run.finalBlocking`、`run.finalAdvisory`；`run.stopReason`；`run.restored`；`run.mode`、`run.task`；
- `run.changedFiles`（前 40 个；配合 `run.fileChanges[].status` 标 `+` added / `M` modified / `−` deleted；更多见 run.json）；`run.policyViolations[]`；`run.outOfScopeFiles[]`；`run.warnings[]`；`run.error`；`run.budget.exceeded` / `exceededBy[]` / `observedChangedFiles` / `elapsedMs`；
- `run.runDir`（缺省回退 `.autoatlas/runs/<runId>`）——带「复制路径」按钮；`resp.summary` 原文（`<pre>`，不渲染 Markdown）。

> 实测提醒：真实 `violation` 运行的 `run.json` 中 `finalVerdict` 可能仍是上一次验证的 `PASS`、`finalBlocking: 0`（策略守卫在再次验证前终止）；UI 以 `status` 红色徽标 + `stopReason` + `policyViolations/outOfScopeFiles` 为准，同时**如实**显示 run.json 里的 `finalVerdict/finalBlocking` 字段（不自造结论）。

**失败响应（JSON `{ "error": "…" }`，另有 500 可带 `runId`）：** HTTP 400 = 参数 / 前置无效（例如 Prompt 不存在、缺 agent 命令、`maxAttempts` 越界、runId 已存在）；HTTP 409 = 已有 rewrite 在运行；HTTP 500 = 运行期错误。UI 映射：409 → 「已有改写正在运行。…」；400 → 「请求无效：…」；500 → 「服务端错误：…」；网络失败 / 非 JSON / 缺 `completed:true` 或 `run` → 错误；**不会自动重试 POST**（避免重复改源），保留全部表单值，可直接再点开始。错误显示在表单顶部的 `role="alert" aria-live="assertive"` 区域。

**运行中：** 表单 / 单选 / checkbox / 关闭 × / 取消 / 开始全部禁用；`dialog[aria-busy=true]` + `.is-running`；进度区 `role="status" aria-live="polite"` 显示「正在执行 Auto Rewrite… Ns」+ spinner；Esc 的 `cancel` 被 `preventDefault()`、点遮罩 / 禁用的取消 / 头部 × 都不会关闭；页脚提示「正在执行… · 不可取消」。只有 fetch 返回 / 抛错后才恢复。**没有取消 API**（client abort 也不会停止服务端运行）。

**完成后刷新：** 仅 `inPlace` 会自动调用现有的 `loadState(true)`：若存在待确认 ops / 已打开标签 / dirty 文件，会出现既有的 `window.confirm('重新载入将丢弃 …')`；取消 → 结果面板的刷新条变黄并说明「项目状态尚未刷新」，提供「重新载入项目状态」按钮（`[data-action="rewrite-reload"]`）再次走 `loadState(true)`；确认成功 → 画布 / 文件更新、已打开标签按既有重载规则关闭，对话框仍保留在结果视图（`关闭` 按钮 / Esc 可关）。`loadState` 现在返回布尔值（成功 true），供刷新条判断；其它调用方忽略返回值。隔离运行**不**请求 `/api/state`、不动源项目；结果底部注明文件留在 run 的 workspace。

---

## 3. 操作指南

**先选模块，再操作**：点击画布卡片 → 右侧 Inspector 显示路径、LOC、文件数、fanIn / fanOut、关联 findings（点标题展开 message / evidence / remediation）。Project 树里的**文件名**与文件 chip 的**文件名**用于打开可编辑文件标签；展开后的**勾选框**仍然只服务于「提取 / 拖拽」这类结构操作。

| 目标 | 怎么做 |
|---|---|
| 展开文件 chips | 点卡片左上角的展开箭头；**双击卡片**；或 `→` 展开 / `←` 收起（卡片聚焦时）。文件 chips 显示文件名、测试文件淡化显示、拖拽手柄 hover 才出现。展开后每行 = **勾选框**（只做提取多选）+ **文件图标/文件名按钮**（打开到编辑器）+ 拖拽手柄 |
| 打开源文件（可编辑） | ① Project 树点**文件名**；② 展开模块后点文件 chip 的**文件名**（点勾选框不会打开；整行仍可拖拽）；③ `Ctrl`+`P` 快速打开输入过滤 / `↑↓` / `Enter`；④ 工具栏的「打开文件」图标（`#btn-quick-open`）打开快速打开。打开后中央出现 `invoice.ts` 文件标签（带 ×），同步选中所属模块并展开其卡片；返回 Architecture.atlas 时保持选中 / 展开。加载中显示 spinner，读取真实 `GET /api/file` |
| 编辑与保存 | 文件标签 = 等宽 `<textarea>` + 行号 gutter（随滚动同步）+ 顶部工具栏（文件名 / 目录 / 已保存·未保存 / 行数·字节 / 定位 / 保存）+ 面包屑。直接改；输入后立即：标签蓝点、工具栏琥珀「未保存」、面包屑 `● 未保存`、文档标题前 `●`、保存按钮启用；gutter 行号实时跟随。`Ctrl`+`S` 或点「保存」→ `POST /api/file` → 成功清 dirty + toast「已保存 …（N B）」；失败保留内容 + dirty + 红色 banner + 重试。`Tab` 插入两个空格；输入框里 `Ctrl+Z` / `Ctrl+F` 保留原生行为。无自动保存；刷新页面时 `beforeunload` 对 dirty 文件提示 |
| 关闭文件标签 | 文件标签 ×：clean → 直接关闭；dirty → dialog「保存对文件的更改？」（`取消` / `不保存` / `保存`）。`保存` 成功才关闭；保存失败关闭对话框但保留标签、内容与错误；`不保存` 丢弃并关闭，磁盘保持上次保存版本。关闭当前文件后切到相邻文件标签，最后一个关闭后回到 Architecture.atlas。未保存 dialog 也可 `Esc` / 点遮罩 / 取消 |
| 看保存 / 读取错误 | 保存失败：文件工具栏下方 red banner（含原因与「重试保存」）+ error toast；失败期间保存按钮可再次点击（或 `Ctrl+S`）。读取失败：标签内错误态（路径 + 原因 + 重试 / 返回画布 / 关闭标签）。离线：说明态「离线演示：无法打开源文件」，无 textarea、不伪造内容 |
| 选文件（用于提取） | 展开后勾选 checkbox；可跨多个展开模块选择；Inspector 的「已选 N 个文件用于提取」会列出完整路径，可「清除选择」。勾选不会打开文件、不改变当前编辑器标签 |
| 移动文件 | 把文件 chip 拖到另一张模块卡片（拖动中目标高亮绿框、来源淡出）；或右键文件 chip →「移入其他模块…」→ 点目标；`Esc` 取消。待确认时文件 chip 第二行显示 `→ 移入 <目标>`，目标卡片显示 `＋N 个文件待移入` |
| 提取新模块 | 勾选 ≥1 个文件 → Inspector「提取为新模块…」→ 预填建议路径（`<区>/extracted`）可改 → 添加。画布上出现绿色虚线 **ghost 新模块卡**（列在所属分区末尾），编译后消失；ghost 右键可移除该待提取项 |
| 重命名模块 | Inspector「重命名…」或 `F2` → 对话框；卡片立即显示新名（铅笔标记），路径行显示新路径；校验：空 / `..` / 空白与特殊字符 / 已存在 / 待确认冲突 |
| 禁止 / 允许依赖 | Inspector 点按钮 → 顶部出现模式横幅（红=禁止 / 绿=允许）→ 点目标模块；或右键模块（菜单前两项）或右键边；`Esc` 取消。已存在 / 待确认的边会叠加红色 / 绿色虚线 + 「禁止 / 允许」tag；悬停边有 tooltip（import 数、涉及的 import 明细、违规说明） |
| 锁定契约 | Inspector「锁定契约」（toggle）；或右键模块。卡片出现琥珀锁图标；再点「解除锁定」 |
| 查看依赖细节 | 悬停任意依赖连线的透明命中区（12px）→ tooltip；**点击**边 → 选中来源模块；**右键**边 → 禁止 / 允许 / 选中来源 / 选中目标 |
| 待确认变更 | Inspector 底部固定区（不论 inspector 滚动位置都可见）：自然语言列表 + 每行单删 + 「撤销」+「清空」；工具栏 ↶ 撤销、🗑 清空（无则禁用）；`Ctrl+Z` 亦可。待确认时 `Architecture.atlas` 标签有蓝点 |
| 编译 | 工具栏蓝色「编译计划」（待确认数在按钮内）；右侧「构建计划」tab 的按钮；`Ctrl+Enter`。编译中按钮转 spinner。成功后自动切到「构建计划」并 toast。 |
| 看 Prompt | 点任一任务卡 → 编辑器新标签 `T0x · Prompt`（可关）；头部有 id、kind、scope 数、依赖、来源（本地引擎 / 离线模拟）、过期 chip 与「复制 Prompt」。正文等宽 + 行号 + 软换行；`##` 标题、代码围栏、行号引用有轻量着色。任务卡复制图标可原地复制。 |
| 找问题 | 底部 Problems：全部 / 阻断 / 提示筛选；点行 → 切回 Architecture.atlas、选中找到定义该 finding 的模块、滚动到卡片（必要时）、在 Inspector 展开对应 finding。工具栏门禁 chip 点击 → 展开 Problems 并过滤为「阻断」。面板可拖顶边调高（96px ~ 56vh），可收起（计数 row 保留）。 |
| 找模块 | 工具栏筛选框：按模块名 / 路径 / 文件名不区分大小写匹配；不匹配卡片与相关边淡出，匹配 0 → 空状态 + 清除。`/`、`Ctrl+F` 聚焦；`Esc` 清空并退出输入（筛选时会自动切回画布 tab）。 |
| 浏览只读内容 | 标签：`Architecture.atlas`（画布）、`quality.yaml`（由 `state.config` 渲染的只读 YAML：行号 + 语法着色 + 复制）、`assessment.json`（`state.assessment` 的只读 JSON：行号 + 着色 + 复制）。Project 树里点这两项也能打开；源码文件现在打开到可编辑文件标签（见上）。整棵树支持单子目录压紧。 |
| 保存冲突（task-23） | 编辑文件 → `Ctrl+S` / 保存 → 请求带 `baseHash`。若磁盘文件在读取 / 上次保存后被外部改动 → HTTP 409 → 弹出 **`#dlg-conflict`「磁盘文件已被外部修改」**（可拖标题栏；显示 path、短 base hash / current hash）：**取消**（或 × / Esc / 点遮罩）→ 本地内容与 dirty 保留、不写盘；**重新载入磁盘版本** → 编辑器换成磁盘当前内容，clean，`savedHash=currentHash`，光标 / 滚动尽量保持；**用我的内容覆盖** → 以 409 的 `currentHash` 为新 `baseHash` 重发当前编辑器内容，成功后磁盘=你的内容、`savedHash=data.hash`、toast 带「上一版已备份 / 已覆盖磁盘上的外部版本」；若再次 409 → 对话框内 hash 更新并提示新的冲突，**不自动循环重试**，需再点一次；覆盖失败（400/500/网络）错误显示在对话框内，本地内容与 dirty 保留可重试。保存进行中按钮 spinner「保存中…」+ 禁用，重复 Ctrl+S 不会重复 POST。 |
| 历史版本 / 恢复（task-23） | 文件编辑器 toolbar → **「历史版本」**（`.ft-history`，`i-history`；仅文件 ready + 本地引擎时显示）→ `#dlg-history`「历史版本 — <file>」：逐项显示备份名（含时间戳）、解析出的时间、大小与 `.autoatlas/backups/…` 路径，最新在前；点击或 `↑↓/Home/End` 选择 → 底部提示将恢复的备份 → 「恢复此版本」。有未保存本地编辑时先 `window.confirm`（取消 → 什么也不发，dirty 保留）；确认 → 恢复当前版本先被备份、写回所选旧版本，UI 再 `GET /api/file` 重载编辑器（clean，`savedHash` = 新 hash）→ toast。失败显示 `#history-error`，编辑器内容仍保留，可重试；空状态「还没有历史备份」；加载失败带「重试」；取消 / × / Esc 关闭不发请求。 |
| 当前文件查找 / 替换（task-27） | 打开可编辑源文件（`.ft-state` ready）→ 工具栏 **「查找」**（`.ft-find`，`i-search`，`data-action="file-find"`）或 **`Ctrl+F`**（编辑器 focused 或 file tab active）→ 编辑器顶部出现非 modal 查找条 **`#file-find`**（`role="search"`）：查找框 `#find-input`（初始聚焦、选中已有 query）、计数 `#find-count`（`1 / N`，空 / 无匹配 `0 / 0`；`role=status aria-live=polite`）、`#find-prev` / `#find-next`（↑↓）、`#find-case`「Aa」（`aria-pressed`，区分大小写开关）、`#find-close` ×；第二行替换框 `#find-replace` + `#find-replace-one`「替换当前」+ `#find-replace-all`「全部替换」；`#find-msg`（role=status）显示「未找到 “…”（区分/不区分大小写）」/「已替换 N 处；没有更多匹配」等。**`Ctrl+H`**（或 file tab active）打开并聚焦 `#find-replace`。输入时即时计数与选中首个匹配；`Enter` = 下一个、`Shift+Enter` = 上一个（find input 内；在 replace input 内 Enter = 替换当前、Shift+Enter = 上一个）；↑↓ 循环（wrap-around）；`Esc` 关闭并回 textarea（保留最后选区）。匹配为**字面量、非重叠**（`aa` in `aaaa` = 2 个），大小写不敏感用 `toLowerCase()`；用 `textarea.setSelectionRange` 选中（不派发 input → 不 dirty），并在 textarea 后加当前匹配 `.file-find-hit` 蓝色底块（textarea 失焦时仍可见；只高亮当前匹配，非全量叠层）。「替换当前」只替换当前选区若它正好是当前 query 的匹配；否则从选区末尾向后找下一个（循环）先选中再替换；替换后重新计算 → 选中替换位置之后的下一个匹配（无则回绕），无匹配时折叠光标 + 提示。 「全部替换」对当前 `doc.content` 的所有匹配（非重叠、按大小写模式）用字面 replacement 一次性拼接替换（`$&` 等按字面插入、不展开）；替换后重新计算：若 replacement 又引入 query，仍显示剩余匹配并提示 `仍有 N 处匹配`，否则 `0 / 0` + `已替换 N 处；没有更多匹配`。**只改当前文件内存内容**：`doc.content` / textarea.value 同步、gutter 行号、`.ft-state` 未保存、tab dirty dot、`●` 标题、保存按钮启用；`savedContent`/`savedHash` 不动，**不自动保存**；`Ctrl+S` 走原保存/冲突/备份流程。空 query / 无匹配 / 空文件时上下一个与两个替换按钮 disabled；查找栏打开时 `#find-input` 保持焦点，`findSelectRange` 会短暂聚焦 textarea 显示原生选区后恢复 find/replace 输入框的焦点与光标，因此可继续键入 / Enter。切到其它文件或非 file tab / 关闭文件 → 自动关闭查找条并清空 query、replacement、大小写（`syncActiveView` + `renderFileView`）；同一文件 Esc 关闭后保留 query。只搜当前文件；不是全项目搜索，不支持正则 / 多行 / 全量匹配高亮 / 替换撤销栈。 |
| 审计证据链 / 模块审计徽标（task-33，plan v3 B1/B2） | 本地引擎连接（`.app[data-conn="api"]`）时：初始 / 手动刷新 / 重开项目 → 先 `GET /api/state`（写 artifacts），再 `GET /api/evidence`（只读、**不带 `run=`**、不跑 commands/agent）→ 校验 `kind === "autoatlas.evidence"` 且 `nodes/evidence/gaps/comparisons` 为数组后存入 `state.evidence`（不合法则丢弃并报非致命错误；从不编造）。**模块徽标**：每个真实 `.module-card` 的 `.mc-head` 在名称与旧 `.flag-badge` 之间显示 `.mc-ev-badge`（`data-ev-status` + `icon` + `.mc-ev-text` 状态词 + `.mc-ev-count` 仅当 finding 数 > 0）：`blocked`（红 error-fill）、`advisory`（琥珀 warning-fill）、`pass`（绿 check）、`unknown` / `not_run`（灰蓝 info）；`role="img"`，`title` + `aria-label` + 模块卡 `aria-label` 都写「审计证据：<status>，N 个 finding（…）」。映射：evidence `kind=module` 节点按 **node.id === 模块 id（`mod:<path>`）→ node.path === 模块 path → node.label === 模块 path** 依次匹配；找不到 → 虚线琥珀「未匹配」徽标（`data-ev-status="unmatched"`，不贴状态）；evidence 未加载/失败/离线 → **无徽标**。旧 `.flag-badge`（assessment 参与度启发式）保留不动，可能与证据徽标不同（如 pass 但有旧 flag-badge）——两者语义不同，见 §7。**节点检查器**：点击模块卡片 → 右侧 Inspector 在「度量」与旧「Findings」之间插入 `#evidence-section`（`data-ev-section="<path>"`）：`.ev-summary`（`.ev-status-badge` 状态 + `.ev-sum-name` + `.ev-sum-meta` finding 数 / 证据事件数 / confidence（仅字段存在时）/ gap 数 + `node` id + `.ev-gap-hint` 缺口提示）；「审计链 module → finding → evidence」下 `.ev-finding-row`（原生 `<button>`，`aria-expanded`，`aria-controls` 指向始终存在的 `.ev-finding-body`；折叠时 body `hidden`）：默认全折叠；点击 / 键盘 Enter 展开 → body 显示 finding node id、path、module 与每个 evidence 事件 `.ev-event[data-ev-id]`：`.ev-event-head` kind chip + status、event id、`<dl class="ev-fields">` 逐项显示实际存在的字段（kind/status/summary/ruleId/severity/message/evidence/fingerprint/line/dimension/sourcePath/provenance/recorded/timestamp，以及任何其它实际键；缺省字段不显示、不补默认）。「全部展开」只展开当前模块的 findings；「全部收起」清空会话展开集；`.ev-refresh` 重新 GET `/api/evidence`（成功 toast 节点/证据/gap 计数）。**gaps**：`.ev-gap[data-ev-gap][data-gap-kind]` 列出该 bundle 的全部 gaps 并标 `.ev-gap-rel`：`相关`（`gap.nodeId` = 当前模块节点或其 child finding）/ `全局`（无 nodeId）/ `其它`（节点不在当前模块）；空数组显示 `.ev-done`。**前后对比 / 人审**：`comparisons[]` 为空 → `.ev-notrecorded[data-ev-notrecorded="comparisons"]`「未记录（not recorded）· 0 条 —— 暂无可对比快照」；`node.before/after` 缺 → `data-ev-notrecorded="before-after"`「未记录（not recorded）· 暂无可对比快照」；`node.review` 缺 → `data-ev-notrecorded="review"`「未记录（not recorded）」。若字段真实存在才以 JSON 只读展示（不生成 diff）；当前 v1 全缺 → 明确空态。**空态 / 失败**：evidence 未匹配 → `.ev-unmatched` 解释 id/path/label 均无对应、未贴状态；加载中 → `.ev-pending`；`/api/evidence` 失败（400/500/网络/格式不符）→ 非致命 warning toast（「证据链未加载：<error>（旧功能不受影响…）」）+ `.ev-unavailable` 显示错误与重试按钮；旧 `findings` / 操作 / 画布仍可用；重试成功恢复徽标。离线性演示（`file://` / demo-state，无 API）：不请求 evidence，不渲染徽标与 evidence 节，旧演示不变。`compile` 成功、`rewrite` 成功（含原位刷新）后 best-effort 重读 evidence（静默；原位刷新由 loadState 负责）。 |
| 执行改写（Auto Rewrite，task-18） | 打开任一任务的 Prompt 标签 → 头部按钮 **`#btn-run-rewrite`「执行改写」**（带 bolt 图标；标题描述提示 POST 端点）或 **构建 → 「执行改写…」**（菜单项仅当当前有 Prompt 任务且连接 api 时可用；无任务显示「先打开 Prompt」，离线显示「需本地引擎」）→ `#dlg-rewrite`（「执行 Auto Rewrite — T01」）：当前任务只读；**Agent 命令**（必填，作为 shell 字符串执行，Prompt 写 stdin，cwd = 工作区；默认读取 / 输入即保存到 `localStorage['autoatlas-studio:agent-cmd']`）；**运行模式**单选（默认隔离运行 / 直接改写原项目 in-place）；**maxAttempts** 1–20 默认 3；高级 **runCommands** checkbox；底部「取消」/「开始改写」。原位：显示红色 warning（会改源文件、snapshot 只保证失败回滚、成功需人工检查），按钮变「确认原位运行」；若存在 dirty 文件 tab，额外列出文件名并**阻止提交**（不发 POST）；隔离不阻止 dirty 文件。开始后表单、×、取消禁用 + spinner + 已用时，Esc / 遮罩 / 禁用按钮均不能关闭；不能取消。完成后同一对话框切结果面板：状态徽标（passed/already_green 绿、exhausted 橙、violation/budget_exceeded/error 红）+ 说明、exitCode、attempts / maxAttempts、finalVerdict / finalBlocking / finalAdvisory、stopReason、restored、budget.exceeded、changedFiles（前 40，带 M/+ /−）、policyViolations、outOfScopeFiles、warnings / error、runDir（可复制）、summary 原文；关闭用「关闭」或 Esc。inPlace 完成后自动按既有确认流程 `loadState(true)`；被取消 → 黄条提示未刷新 + 「重新载入项目状态」按钮；隔离不刷新。离线 file:// / demo 模式下按钮与菜单禁用并说明需本地引擎 |
| 快速打开 `Ctrl+P` | 顶部居中的 Search Everywhere 风格浮层（轻遮罩）：默认列出 `projectMap.files` 全部 18 个（`x / 18 files`）；输入按 ① basename 前缀 ② basename 子串 ③ 路径子串 ④ basename 子序列 打分排序；命中片段用 `<mark>` 高亮。`↑`/`↓` 选择（可环绕）、`Enter` 打开并聚焦编辑器、`Esc` 关闭并恢复原焦点、鼠标 hover 改选中 / 点击打开；空结果有提示；`Tab` 被浮层捕获不离开。`Ctrl+P` 再按一次也关闭。离线也可列出 / 选择（打开后为不可用说明） |
| 菜单栏（task-10 补全） | 顶部六组（窗口仅桌面）：**文件** = 快速打开 `Ctrl+P` / 保存当前文件 `Ctrl+S` / 关闭当前标签（dirty 走未保存 dialog）/ 重新载入状态 / 导出 Studio 快照… / 打开操作指南；**编辑** = 撤销编辑器输入 `Ctrl+Z` / 重做编辑器输入 `Ctrl+Shift+Z` + 撤销最后一笔待确认变更 / 清空待确认变更 / 复制待确认 Ops JSON（都按可用性禁用）；**视图** = Project 工具窗（✓ `Alt+1`）/ Atlas 助手右侧面板（✓ `Alt+3`）/ Problems 面板（✓ `Alt+2`）/ Architecture.atlas / quality.yaml / assessment.json（✓）/ 折叠全部目录 / 展开全部目录 / 重置面板宽度 / 重置浮窗位置；**构建** = 编译计划 / 显示构建计划 / 复制当前 Prompt / **执行改写…**（task-18；有 Prompt 任务 + 本地引擎才可用）；**窗口**（仅 `html.is-desktop`）= 最小化 / 最大化窗口·还原窗口（按 `isMaximized` 切换 label + icon）/ 关闭窗口（dirty 走 confirm）；**帮助** = 快捷键与操作指南 / 关于 AutoAtlas Studio…（v0.3.0）。菜单栏最右显示 `v0.3.0`。`↑`/`↓`/`Home`/`End` 移动（跳过禁用项）、`Enter`/`Space` 执行（原生按钮）、`Esc` 关闭并把焦点还给触发按钮；`Tab`/点击外部/滚动/resize 关闭；菜单 `max-height: calc(100vh - 14px)` 可滚、位置 clamp。右键菜单同样支持 ↑↓/Enter/Esc 并恢复原焦点。 |
| 边栏调宽（task-10） | 左右分隔条 `#resizer-left` / `#resizer-right`（`role="separator"`、`tabindex=0`、`aria-valuemin/max/now`、`aria-controls`）：拖动实时改宽，释放后写 `localStorage['autoatlas-studio:panel-widths']`，刷新 / 重新载入保持；双击手柄（或 视图→重置面板宽度）恢复默认 **200 / 296**（≥1500px 响应式 214 / 308）；键盘 `←`/`→` ±12px（Shift ±40）、`Home`/`End` 到 min/max；Project 168–430px、右栏 236–480px，并受窗口约束（两侧 rails 68px + 编辑器至少 ≈300px）；窗口 resize 重新 clamp。面板隐藏时手柄随之隐藏；手柄是 6px 宽负边距 overlay（默认 `stageW` 等布局不变）。 |
| Project 头部（task-10） | 标题右侧 4 个按钮：刷新（重新载入 `/api/state`，走 `loadState(true)` 确认）、展开全部目录、折叠全部目录、关闭面板（均有 title + aria-label）。文件树：点文件名打开到编辑器并自动展开到文件路径；当前文件 tab 对应行 `is-selected` + 右侧小圆点 `is-open`（tab 开着但切到别的视图时仍保留 `is-open`）；树展开状态写 `localStorage['autoatlas-studio:tree-expanded']`，刷新保持。 |
| 浮窗拖动（task-10） | `#dlg-rename` / `#dlg-extract` / `#dlg-help` / `#dlg-unsaved` / `#dlg-about` 与快速打开 `.qo-panel`：拖 `.dlg-head` / `.qo-head`（快速打开左端有 `.qo-grip` 抓手）移动；`pointerdown` + `setPointerCapture`；输入框 / 按钮 / 链接 / label 等不触发；**6px 视口边界 clamp**；双击标题栏空白区域复位居中；每个浮窗按 `dialog.id`（快速打开 key `'quick-open'`）各自记忆偏移，互不串；窗口 resize 重新 clamp；视图→重置浮窗位置全部居中。头部 `cursor: move`、`user-select:none`；头内输入仍可输入 / 选中，按钮仍可点（包括帮助的 × 关闭）；原生 dialog 的 Esc / 焦点 / aria 不变。 |
| 左右竖栏（task-10） | Project：未打开 → 打开并 active；开着但未 active → 只激活（不误关）；已 active → 收起（Architecture 恢复 active）。Problems：折叠 → 打开；开着但未 active → 激活；已 active → 折叠。Architecture：切回画布并 active。Inspector / Atlas（plan）：已 active → 收起右栏；否则打开并切到该 tab（`aria-pressed` 同步）；右栏 rtabs 点击照旧。所有 rail 按钮含 title / aria-label + `aria-controls`。 |
| 帮助 / 关于 | 顶栏 `?`、左竖栏底部 `?`、帮助菜单 → 操作指南 dialog（图形操作、快捷键、离线 vs 本地引擎、Tauri 桌面版；帮助内容 `max-height: min(640px, 100vh−32px)` 内部滚动，sticky 头部）；帮助菜单 → **关于 AutoAtlas Studio…**（v0.3.0 + 引擎版本取自状态栏 `#sb-engine` + 当前项目 + 连接方式；可一键打开操作指南）。 |

### 键盘

| 快捷键 | 行为 |
|---|---|
| `Ctrl` + `P` | 打开 / 关闭快速打开（列 `projectMap.files`，输入过滤；`↑↓` 选择、`Enter` 打开、`Esc` 关闭；在编辑器中也可用） |
| `Ctrl` + `S` | 保存当前文件标签（`POST /api/file`，带 `baseHash`）；若磁盘被外部改动 → 打开 `#dlg-conflict`（`Esc` = 取消并保留本地未保存编辑）；保存进行中重复按不会重复提交；无文件标签时仅阻止浏览器“保存网页”弹窗；对话框打开时不响应 |
| `Tab`（文件编辑器内） | 在光标处插入两个空格（Shift+Tab 不处理）；输入框中的 `Ctrl+Z` / `Ctrl+F` 走浏览器原生撤销 / 查找 |
| `Ctrl` + `Z` | 编辑器中为原生撤销；其它位置撤销最后一笔待确认变更。也可从 **编辑** 菜单选「撤销编辑器输入 / 重做编辑器输入」（`Ctrl+Shift+Z` 为编辑器重做提示）或「撤销最后一笔待确认变更」 |
| `Alt` + `1` / `2` / `3` | 显示 / 隐藏 Project 工具窗 · Problems 面板 · 右侧面板（Inspector / Atlas 助手）；对话框或快速打开打开时不响应 |
| `↑` `↓` `Home` `End` `Enter` `Esc`（菜单） | 菜单打开时焦点在第一项；`↑↓`/`Home`/`End` 在可用项间移动（跳过 disabled）；`Enter`/`Space` 执行；`Esc` 关闭并回焦点到触发按钮；`Tab` 也会关闭；触发按钮上 `→`/`←` 在菜单栏间移动（有菜单打开时直接切换菜单），`↓` 打开 |
| `←` / `→`（分隔条聚焦） | 每次 ±12px（Shift ±40）调宽当前边栏：左分隔条 → 右增宽；右分隔条 ← 增宽；`Home`/`End` 到 min / max；`double-click` 重置默认 |
| `Ctrl` + `Enter` | 编译计划 |
| `Esc` | 关闭快速打开 / 关闭弹出菜单 / 取消禁止·允许·移入模式 / 清空并退出筛选 / 收起已展开的 finding（对话框由原生 `<dialog>` 处理；浮窗拖动不改变此行为） |
| `F2` | 画布激活时重命名当前选中模块 |
| `Ctrl` + `F` / `Ctrl` + `H` | 可编辑源文件（file tab ready）：打开 `#file-find` 并聚焦查找框 / 替换框（拦截浏览器原生查找 / 历史页）；拦截仅当没有 dialog / 快速打开、且焦点不在其它 input / textarea（如 `#module-search`）时生效；非 file tab 时 `Ctrl+F` 仍聚焦模块筛选框，`Ctrl+H` 不被拦截。查找条内：`Enter` 下一个、`Shift+Enter` 上一个（find input）；在 replace input 内 `Enter` 替换当前、`Shift+Enter` 上一个；`Esc` 关闭并回编辑器（全局 Esc 在查找条打开时也先关它）。替换后 `Ctrl+Z` 是 textarea 原生 undo（可能不覆盖直接赋值式替换；见 §7） |
| `/` | 聚焦模块筛选框（focus 在文本输入中时不触发） |
| `→` / `←`（卡片聚焦） | 展开 / 收起文件 chips |
| `Enter` / `Space` | 选中聚焦的模块卡片 / 激活任务卡 / 切换 tab（tab 上）；快速打开中 `Enter` 打开选中文件 |
| 鼠标右键 | 模块、文件 chip、依赖连线、ghost 新模块的上下文菜单 |
| 双击模块 | 展开 / 收起文件 chips |

### 桌面版（Tauri）窗口行为

- **检测**：仅当 `window.__TAURI__?.window?.getCurrentWindow` 存在（Tauri v2 `withGlobalTauri: true`）才进入桌面模式：给 `<html>` 加 `is-desktop`，并缓存 `getCurrentWindow()` 的窗口对象。浏览器模式没有 `is-desktop`，`#win-min` / `#win-max` / `#win-close` 保持 `display:none`（`tabindex="-1"`，不进入 tab 顺序）。
- **窗口按钮**（标题栏右上，每个 46px 宽，占满 34px 标题栏高度；桌面模式标题栏右内边距归零、`user-select:none`）：
  - `#win-min` → `win.minimize()`
  - `#win-max` → `win.toggleMaximize()`，随后 `await win.isMaximized()` 把按钮 icon / title / `aria-label` 在「最大化」（`i-square`）与「还原」（`i-restore`）间切换（`dataset.maximized` = `0/1`）；窗口 resize 后 180ms 防抖刷新一次状态
  - `#win-close` → 若 `fileDocs` 有 dirty 文件，先 `window.confirm('有 N 个文件尚未保存。仍要关闭窗口吗？…')`，取消则不调用；确认（或没有 dirty）才 `win.close()`；同时置 `beforeunload` 放行标记，避免 WebView 再次拦截
- **拖拽标题栏**：在 `.titlebar` 上 `mousedown`（主键）且目标不是 `button / a / input / textarea / select / label / summary / [contenteditable] / [role=button|tab|menuitem] / [aria-haspopup] / .project-widget / #win-controls` 等交互元素时：
  - `detail === 2` → `preventDefault()` + `toggleMaximize()`（双击空白；不启动拖拽）
  - 其它（`detail === 1`）→ `preventDefault()` + `win.startDragging()`（调用失败只 `console.warn`，不打断界面）
  - 另监听 `dblclick` 作为“仅合成 dblclick”的兜底；与上一条的 `detail === 2` 用 120ms 时间戳去重，确保一次真实双击只切换一次。
- **`data-tauri-drag-region` 兜底**：HTML 里 `<header id="titlebar" data-tauri-drag-region>` 默认带着；当检测到 Tauri 且 `startDragging` 可用（JS 主路径生效）时在初始化时 **移除** 它——Tauri v2 内置的 drag 脚本也会处理双击最大化，保留会导致一次双击切换两次。若 `startDragging` 不可用，则保留属性让 Tauri 内置拖拽生效，同时 JS 的拖拽 / 双击处理直接不介入。浏览器模式下该属性是惰性的，无 Tauri 注入脚本，不会产生任何行为。
- **窗口菜单（task-10）**：仅当 `html.is-desktop` 时菜单栏出现第 5 组「窗口」（`data-menu="window"`；CSS 在浏览器模式设为 `display:none`，因此浏览器始终是 文件/编辑/视图/构建/帮助 5 组）。菜单：**最小化** → `minimizeTauriWindow()`；**最大化窗口 / 还原窗口**（label + icon 由 `tauriIsMaximized` 驱动，`toggleWindowMaximize()` 后经 `isMaximized()` 刷新）；**关闭窗口** → `closeTauriWindow()`（与 `#win-close` 共用 dirty `window.confirm` 守卫）；caption「Tauri 桌面窗口 · 仅桌面版」。
- 以上桌面行为用**注入的 mock `window.__TAURI__`** 在 Edge 中验证调用序列（task-7 96 项 + task-10 窗口菜单 21 项，见 §6）；task-7 还真实启动过 `desktop/target/debug/autoatlas-desktop.exe` 验证了 `is-desktop` / 3 个窗口按钮 / 真实最大化 / `close()`（见 §6）。task-10 的「窗口」菜单未在真实 Tauri 窗口里重新点验（当时已有其他桌面实例在运行，不干扰）；它复用同一 `is-desktop` 检测与窗口 API，mock 验证 21 项全过。

**可访问性实现**：图标按钮都有 `aria-label` / `title`；tab 用 `role="tab"` + `aria-selected`；问题 / 待确认 / 计划等动态内容可键盘到达；重渲染前捕获 `data-focus-key` 并在新 DOM 中恢复焦点（文件编辑器的 textarea 不参与整体重渲染——输入时只增量更新 tab / 工具栏 / gutter，游标与焦点保留）；toast 是 `aria-live="polite"`；快速打开为 `role="dialog"` + `aria-modal`、列表 `role="listbox"` / `option`、input `role="combobox"` + `aria-activedescendant`（键盘可用，焦点陷阱仅在输入框内）；**菜单**：`role="menuitem"` / `role="menuitemcheckbox"` + `aria-checked`；打开菜单即聚焦第一项可用项，Esc 回触发按钮；**分隔条** `role="separator"` + `aria-valuemin/max/now`（键盘调节）；**rail** 的 title / aria-label / aria-pressed / aria-controls；颜色状态都同时带图标或文字（不仅靠颜色）；`prefers-reduced-motion` 下禁用动画。**未做**：正式屏幕阅读器走查、高对比度主题、原生 dialog 之外的完整焦点陷阱；浮窗拖动仅指针（见 §7）。 

---

## 4. 离线演示：`demo-state.js`

- **数据**：`state` 是 `{ repo, projectMap, assessment, config }`，前三个 JSON 原样来自 `examples/polyglot-demo/.autoatlas/`（`quality.yaml` 按 `src/config.rs` 的默认字段转成 `config` 对象）。所以离线画布与真实引擎画出的 polyglot-demo 完全一致。
- **mock compile**：`window.ATLAS_DEMO.compile(state, ops)` 复刻 `src/structure.rs` 当前的确定性行为：
  - 桶顺序：`extractModule`（structure）→ `renameModule` → `moveFile`（refactor）→ `forbidEdge`（boundary），桶内按 title 排序；按 title 去重；`T01…` 编号；`dependsOn` = 之前任务中 scope 有交集的（DAG 是轻量规则，不是完整静态分析）；
  - warnings 文案同 `structure.rs`（`Policy note…`、`LOCKED contract…`、`no existing dependency found…` 等）；summary 形如 `N task(s) from M op(s), K warning(s)`；
  - `ops` 原样回显；任务对象字段完全同契约。
- **Prompt**：浏览器读不到源码，因此 mock prompt **明确写着** `Mode: offline demo (browser mock). Repository files were NOT read…`，`READ` 一节说明离线不提供行号上下文，并提示用 `atlas studio` 重新编译拿真实上下文；`INVARIANTS` 会用 `state.config` 的 boundary 规则生成。计划视图与 Prompt 标签都会标「离线模拟」。
- **文件编辑离线**：没有 `/api/file`。打开文件标签会显示「离线演示：无法打开源文件」说明（含路径与原因、返回画布 / 关闭标签），**不创建 textarea、不伪造文件内容、不写入**。`Ctrl+P` 仍能列出 / 选择 `projectMap.files`，选中后同样落在说明态。离线可用的仍是：画布、结构 ops、mock compile、Prompt（无真实上下文）、只读 quality.yaml / assessment.json。
- **同步责任**：若 `src/structure.rs` 的桶顺序 / 文案改了，要同步 `demo-state.js`（两处都在仓库里，便于对照）。离线 mock 只用于 API 不可用时的 UI 演示，不冒充服务端结果。

---

## 5. 视觉设计（JetBrains New UI Dark）

原则：**扁平面板 + 1px 分隔线 + 克制蓝**；卡片 6px 圆角、面板 8px、弹层 6px；无渐变、无大圆角、无阴影卡片（仅弹层 / tooltip / dialog / toast 有阴影）；字号小而清晰（UI 12–12.5，辅助 10.5–11.5，代码 12/20 等宽）；信息密度优先。

### Token（`style.css` `:root`）

| 类别 | 变量 → 值 | 用法 |
|---|---|---|
| 表面 | `--bg #1e1f22` · `--bg-panel #2b2d30` · `--bg-inset #232528` · `--bg-menu #2d2f33` | 编辑器 / 工具窗 / 内嵌块 / 弹层 |
| 交互 | `--bg-hover #35373b` · `--bg-pressed #3d4046` · `--bg-selected #2e436e` · `--bg-card-selected #273246` · `--bg-input #1e1f22` | hover / 按下 / 菜单选中 / 选中卡片 / 输入 |
| 描边 | `--border #393b40` · `--border-soft #323439` · `--border-strong #43464c` · 焦点 `#5c95ff` | 面板 / 行 / 控件 / focus ring |
| 文本 | `--text #dfe1e5` · `--text-strong #e8eaed` · `--text-2 #bcbec4` · `--text-3 #8c9199` · `--text-4 #6f747c` | 四级层次 |
| 强调 | `--accent #3574f0` · hover `#4682fa` · pressed `#2c63d4` · `--accent-text #8ab4ff` · soft `rgba(53,116,240,.15)` | 主按钮、选中边框、tab 下划线、focus |
| 语义 | 红 `#f75464`（`--red-text #ff8a94`）· 琥珀 `#e5b14a` · 绿 `#5fb865` | 阻断 / 边界 / 循环；advisory / warning / 锁定；通过 / 允许 / 提取 / 移入 |
| 语法 | key `#cf8e6d` · string `#6aab73` · number `#2aacb8` · comment `#7a7e85` · heading `#7fb2ff` | 只读 YAML / JSON / Prompt |
| 语言标识 | TS `#4c9eea` · Python `#43b5a5` · JVM `#d9a441` · C++ `#c77b9b` | 仅分区圆点 / 小标签 / 文件图标（不承担错误语义） |

**字体栈**（不打包、不联网）：`Inter, "Segoe UI Variable Text", "Segoe UI", "Microsoft YaHei UI", "Microsoft YaHei", "PingFang SC", "Noto Sans SC", system-ui, sans-serif`；等宽 `"JetBrains Mono", "Cascadia Mono", "Cascadia Code", Consolas, "SFMono-Regular", Menlo, monospace`。本机有 Cascadia Mono 所以实拍等宽为 Cascadia（与 JetBrains Mono 同族气质）；装有 Inter / JetBrains Mono 的机器会优先使用。

### 布局常量

| 区域 | 尺寸 |
|---|---|
| 标题栏 / 菜单栏 / 主工具栏 | 34 / 25 / 38px |
| 编辑器 tab / 面包屑 | 35 / 27px |
| 左侧 / 右侧工具窗竖栏 | 34px（图标 + 旋转英文标签；激活项左侧 / 右侧 2px 蓝色指示条） |
| Project 面板 | 200px（≥1500 时 214px） |
| Inspector / Atlas 助手 | 296px（≥1500 时 308px） |
| Problems（底部） | 默认 142px；可拖 96px–56vh；收起后 31px |
| 状态栏 | 24px |
| 画布 | 每分区一列（`gap 14px`），stage 最大宽 1300px 居中；列内卡片按 `projectMap.modules` 顺序；列宽随窗口自适应（1280 时约 158px / 卡片 142px） |

### 关键状态

- 卡片：hover `#303237` + `#4b5057` 边框；selected 蓝框 `#3574f0` + 蓝调底 + 内阴影；focus-visible 2px 高亮蓝轮廓；被边 hover 涉及 → 轻微提亮边框；filter 不匹配 → 22% 透明度且不可点；拖放目标 → 绿框 2px；ghost 新模块 → 绿色虚线；pending 重命名 / 锁定 / 移入 / 提取各有小图标或次级行。
- 模式：`#app.mode-forbid / mode-allow / mode-move` → 顶部内联 banner（不遮画布）+ 目标卡片 hover 变红 / 绿 / 蓝；`Esc` 或 banner `×` 取消。
- 边：普通 `#5c6169`、循环红实线、边界红虚线、选中关联加粗提亮并显 tag、不相关边 24% 透明度、hover 2.2px 加亮 + tooltip；待确认禁止 / 允许 → 亮红 / 亮绿虚线 + 小圆角 tag（基础 tag 被替换避免重复）。
- 滚动条：10px 细条、透明 track、圆角 thumb；画布底是极淡的 18px 点阵（`rgba(255,255,255,.05)`），不做渐变。
- 动效：仅 0.1–0.16s 的颜色 / 边框过渡、弹层 / toast 进入、spinner、boot 进度条；`prefers-reduced-motion: reduce` 全关。
- 图标：`index.html` 内联 `<symbol id="i-*">`（16×16，1.35–1.5 描边，`currentColor`）；favicon 是 data URI SVG，无外部请求。

### 文件编辑 / 快速打开 / 桌面窗口（task-7 增量）

- **文件编辑器**：`#view-file` = 38px 工具栏 + 可选错误 banner + `file-editor`。gutter `#202225`、宽 56px、行号 10.6px、行高 20px、右边 1px `#2c2e33`；textarea 12.5px 等宽、行高 20px、`padding 10px 16px 40px 12px`、`wrap=off`（横向滚动）、`tab-size:2`、caret `#8ab4ff`、选区 `rgba(53,116,240,.42)`；gutter 内层随 textarea 的 `scrollTop` 位移保持与文本逐行对齐。工具栏：文件类型色图标 + 文件名 + 目录 + 状态（clean = 灰绿「已保存」；dirty = 琥珀 `#efc16b` chip + 6px 圆点「未保存」）+ 右侧 `N 行 · N B`（≤1339px 隐藏）+ 「定位」+ 主蓝「保存」（clean / saving 时禁用；**禁用主按钮改为中性 `#34373c`**，不是半透明蓝）。dirty 的 tab 圆点、面包屑 `● 未保存`、文档标题前 `●` 同步变化。错误 banner：`--red-soft` 背景 + 红色下边框 + 重试按钮。
- **文件标签**：与只读 tab 同一套 `.etab`（下划线 + 圆角；图标用文件语言色）；带 `×`（hover 高亮）；同名 basename 的多个文件同时打开时，标签名用 `父目录/文件名` 区分（如 `billing/invoice.ts`），tooltip 始终显示完整路径。
- **快速打开**：`z-index 72`、`rgba(8,9,11,.34)` 轻遮罩、顶端 78px；596px 面板、8px 圆角、`#2d2f33` 底 + `#51555e` 描边 + 大阴影；头部 40px 输入（图标 + 13px 文字 + `Esc` hint）；行高 27px，选中 / hover 用 `--bg-selected #2e436e` / `#393c41`，匹配 `<mark>` 用 accent soft；底部 30px 提示 `↑↓ 选择 · Enter 打开 · Esc 关闭 · x / 18 files`；空态、错误态文字与其它空状态一致。
- **桌面窗口按钮**：只在 `html.is-desktop` 下显示（`display:none → flex`）；46px 宽、占满 34px 标题栏高度、无圆角（Windows 11 titlebar 风格）、图标 12–13px；hover `#3a3d43`，关闭 hover `#c42b1c`；桌面模式标题栏 `user-select:none`、右 padding 归零。未保存确认继续使用现有 dialog token（`dlg-unsaved`）。
- 新增图标（内联 symbol）：`i-save`、`i-square`、`i-restore`、`i-goto-file`（快速打开）；窗口最小 / 关闭复用 `i-minus` / `i-x`。

### 菜单 / 可调宽边栏 / 浮窗（task-10 增量，style.css §18）

- **菜单栏**：`.menubar-ver` 最右 `v0.3.0`（9.6px mono、`#6e747d`）；`窗口` 触发器在浏览器 `display:none`、`html.is-desktop` 下 `inline-block`；菜单 `max-height: calc(100vh - 14px)` + `overflow-y:auto`；checkable 项 `role="menuitemcheckbox"`，选中显示 ✓（`.menu-ico` 浅蓝 `#b9c8e6`），未选中的 `.menu-ico` 占位隐藏保持对齐；不新增花哨颜色（沿用 `--bg-menu` / `--bg-selected` / `--border`）。
- **可调宽边栏**：`.panel-resizer` 6px 宽、`margin: 0 -3px`、`z-index:8`、`cursor: col-resize`；`::after` 2px 指示线，只在 hover / 拖动 / `:focus-visible` 时变 `var(--accent)`（拖动时 3px）；拖拽中 `body.is-resizing-panels` 禁选区 + col-resize cursor；`is-project-closed` / `is-right-closed` 时隐藏对应手柄。宽度通过 `#app.style.setProperty('--project-w' | '--inspector-w', px)` 覆盖（未设置时回落到 `:root` 的响应式默认 200/296 与 ≥1500 的 214/308）。
- **Project 头部**：`.tw-actions .icon-btn.sm` 21×22px，让 4 个按钮在 168px 最小宽度下仍不挤掉标题；展开全部用 `i-chevrons-down`，折叠全部用 `i-collapse`，刷新 `i-refresh`，关闭 `i-x`。树中打开但非 active 的文件：`.tree-row.is-file.is-open::after` 5px 蓝点 `#8ab4ff`（`is-selected` 时 `#d9e6ff`、字体 500）。
- **浮窗**：dialog 用 CSS `translate` 属性存偏移（**不**用 transform，避免与 `dialogIn` 的 transform 动画冲突）；`.dlg-head` / `.qo-head` `cursor: move` + `user-select:none`，`.dlg-head` sticky 顶部 + 不透明 `--bg-panel`（内容滚动时标题栏可继续拖）；拖动中 `.is-dragging` 头部背景略亮（`#303339` / `#33363b`）；`.qo-grip` 17px 抓手（`i-grip` 11px、hover 变亮）。`dialog.dialog { max-height: calc(100vh - 16px); overflow-y:auto }`；帮助 `dialog.dialog.dialog-wide { max-height: min(640px, calc(100vh - 32px)) }`，1280×760 仍有上下拖动空间。
- **关于对话框**：430px 宽；32px 品牌 mark、15px 标题、`v0.3.0` 蓝字 chip、`.about-table` 两列（标签 76px 灰、值 mono 10.5px）。窗口按钮、菜单、浮窗均未引入外部字体 / 图片。

### Auto Rewrite 对话框 / 结果面板（task-18 增量，style.css §19）

- **入口**：Prompt 头 `.ph-run` 边框 / 文字用 accent 蓝的次级按钮（`.btn-primary` 仍是「复制 Prompt」，旧测试与视觉层级不变）；`i-bolt` 为新内联 symbol（菜单 / 按钮 / 进度共用 currentColor）。
- **对话框**：`dialog.dialog.dialog-rewrite { width: 640px; max-width: calc(100vw - 32px) }`；`.dlg-body { max-height: calc(100vh - 196px); overflow-y:auto }` 让头（sticky）和页脚（取消 / 开始 / 关闭）始终可见；沿用 task-10 的 `.dlg-head` 拖动、clamp、双击复位与 Esc。`.rw-task` 灰底条显示只读任务 id（mono 蓝 chip）+ 标题；`.rw-mode-grid` 两列单选卡（`:has(input:checked)` accent 边 + 蓝底），说明字号 10.4px；focus ring 沿用全局。`.rw-warn` 红色左侧 3px 条 + 淡红底（`rgba(247,84,100,.08)`），内含 `.rw-dirty` 虚线分隔；`#rewrite-error` 在表单顶部（`role=alert`），深红底淡红边，提交校验失败时无需滚动即可看到；`.rw-progress` 淡蓝条 + 15px `.rw-p-spin` 旋转圈（复用 `@keyframes spin`）+ `#rewrite-elapsed` mono 蓝计时。忙碌时 `.is-running` 让页脚提示变蓝、头部 × 淡化禁用（opacity .3）。
- **结果**：`.rw-badge` 4 态：`is-green`（`#9be0a4` on rgba(95,184,101,.14)）、`is-amber`（`#f0c56f`）、`is-red`（`#ffa0a8`）、`is-neutral`；徽标带图标（check / warning / error-fill）+ 英文 status 原文，颜色之外另有文字。`.rw-chip.is-inplace` 琥珀色原位标签。`.rw-meta-grid` 2 列 mono 值（`is-good` 绿 / `is-bad` 红 / `is-warn` 橙）；`.rw-section-title.is-bad/.is-warn`、`.rw-inline-list`（红 / 橙项）、`.rw-filelist`（`+` 绿、`M` 橙、`−` 红、最多 112px 高内滚，前 40 行）、`.rw-runline` 虚线 + `code`（`user-select:all`）+ 复制按钮；`.rw-summary` 等宽原文 `pre-wrap` 最大 196px 内滚；`.rw-refresh` 蓝框 / `.is-warn` 黄框；`.rw-warnline`（warnings / 预算超限）与 `.rw-errline` 为橙 / 红淡底。
- 未引入图片 / 字体 / 依赖；对话框在 1280×800 完整可见（见 19–23 截图）。

### 保存冲突 / 历史版本（task-23 增量，style.css §20）

- **toolbar**：`.ft-history` 中性深灰描边小按钮（`i-history` 12px）放在行数 / 定位 / 保存之间；`.ft-save` 仍是唯一 primary。
- **冲突 dialog**：`dialog.dialog.dialog-conflict { width: 610px; max-width: calc(100vw - 32px) }`；`.cf-desc` 正文 11.4px，关键句 `.cf-desc strong` 淡红；`.cf-file` 灰底条 path；`.cf-meta` 两列：`本地保存所基于的 hash` / `磁盘当前 hash` 用 mono 淡蓝小 chip（短形式 12 位 + `…`，全文在 title）；`.cf-opt` 两张说明卡，覆盖选项 `.is-danger` 红框淡红底；`.cf-overwrite` **暗红**（`#a83d47`，hover `#b94a55`）——破坏性操作与蓝色 primary 区分；busy 时 `.is-running` 头部 × 淡化、按钮禁用。`#conflict-error` 与 rewrite 共用 `.field-error.rw-error`（红框淡红底，role=alert）。
- **历史 dialog**：`dialog.dialog.dialog-history { width: 620px }`；`.dlg-body` 最大高 `calc(100vh - 200px)` 内滚；`.hist-list` 最大高 282px 内滚、`.hist-row` 每项左侧 `.hist-radio` 圆点、`.hist-name` mono 10.5px、`.hist-sub` 时间 / 大小 / 路径 10px 灰、右侧 `.hist-bytes`；选中 `.is-selected` 蓝边淡蓝底 + radio 实心；`.hist-empty`（空 / loading / error）；`.hist-selected` 蓝提示条；`#history-error` 同 `.field-error`。未引入图片 / 字体 / 依赖。

### 当前文件查找 / 替换（task-27 增量，style.css §21）

- **toolbar**：`.ft-find` 中性深灰描边小按钮（`i-search` 12px，「查找」），在行数 / 历史版本 / 定位 / 保存之间；`.ft-save` 仍是唯一 primary；`.ft-history` 照旧。
- **find bar**：`.file-find` 位于 toolbar / banner 之下、`#file-body` 之上（非 modal、在文档流中挤压编辑器高度，不覆盖文本）。`flex-direction: column; gap:5px; padding:6px 10px 7px; background:#25272b; border-bottom:1px solid #2b2d31`。每行 `.ff-row` flex + gap 5px；`.ff-ico` 16px 灰（search / arrow-in），`.ff-label` 28px 10px 灰；`.ff-input` 高 26、`font: 11.2px var(--font-mono)`、`#1e2023` 底、`#3e4249` 边，`focus-visible` accent 边 + 外圈；`.ff-count` mono 10.4px 淡蓝（`min-width:50px`、tabular-nums），无匹配 `.is-nomatch` 淡红；`.ff-nav` / `.ff-close` 26px；`.ff-case` Aa 按钮 30×26 mono 粗体，`aria-pressed=true` 时 accent 边 + 蓝底；`.ff-act`（替换当前 / 全部替换）高 26 白字中性按钮；`.ff-msg-row` / `.ff-msg` 10.5px（`.is-nomatch` 红 / `.is-ok` 绿）；`.file-find.is-nomatch #find-input` 红边。
- **当前匹配高亮**：`.file-find-hit` 绝对定位块（`z-index:0`、`pointer-events:none`、`background: rgba(53,116,240,.34)`、内阴影蓝边、圆角 2px）放在 textarea **后面**；查找条打开时 `.file-editor.is-find-open .file-textarea { background: transparent; position: relative; z-index:1 }`，于是文字仍在最上层、色块从背后透出。位置由等宽字体度量（canvas `measureText` 取 10 位数字平均宽）+ `line-height` 20px + textarea padding / scrollLeft / scrollTop 计算；已滚出视口时隐藏。**只高亮当前匹配**（不是所有匹配的叠层）；tab 按 tab-size 2 近似为 2 格、水平滚动 / 垂直滚动同步；无额外布局节点 / 不改选区文本。
- **原生选区**：`findSelectRange` 用 `ta.focus({preventScroll:true})` + `ta.setSelectionRange(start,end)` 显示原生选区，然后立刻把焦点与输入 caret 恢复到 find / replace 输入框（保存/恢复 `selectionStart/End`），所以选中文本仍是原生选区（可复制等）且键入不中断；`setSelectionRange` 不派发 `input` → 不触发保存 / dirty。未引入图片 / 字体 / 依赖。

### 审计证据链 / 模块审计徽标（task-33 增量，style.css §22）

- **模块徽标 `.mc-ev-badge`**：位于 `.mc-head` 右侧（锁图标之后、旧 `.flag-badge` 之前）；`display:inline-flex; height:16px; padding:0 4px; gap:2px; border-radius:3px; font: 8.6px var(--font-mono)`；图标 9px + 状态文字 + `.mc-ev-count`（9px 粗体，仅 finding 数 > 0）。状态色 / 图标：`.is-blocked` 红 `error-fill`；`.is-advisory` 琥珀 `warning-fill`；`.is-pass` 绿 `check`；`.is-unknown` / `.is-not_run` 灰蓝 `info`；`.is-unmatched` 虚线琥珀 `warning`「未匹配」。**不是仅靠颜色**：图标形状不同 + 文字状态 + `role="img"` + `title`/`aria-label`（模块卡 `aria-label` 末尾追加审计摘要）。徽标会占用 `.mc-head` 横向空间：带旧 flag-badge 的 blocked/advisory 长名模块名称可能显示省略号（`.mc-path` 仍完整，卡片 `title`/`aria-label` 有全路径）；不改变卡片点击 / 展开 / 拖拽 / 连线。绿 pass 只表示该模块在证据投影里没有 finding 节点，不等于行为已被测试（title 与 Inspector 都明说）。
- **Inspector `.ev-section`**：#evidence-section 插在「度量」之后、旧 Findings 之前。`.ev-summary` 8px 内边距、左侧 3px 状态色条（`.ev-st-blocked` 红 / `.ev-st-advisory` 琥珀 / `.ev-st-pass` 绿 / unknown/not_run 灰）；`.ev-status-badge` 19px 高；`.ev-sum-meta` 10px 三/四项（finding 数、证据事件数、gap 数；confidence 仅存在时）；`.ev-gap-hint` 顶部分隔线 + 琥珀警告 icon；`.ev-subhead` 10.4px；`.link-btn` 「全部展开 / 全部收起」蓝字小按钮；`.ev-finding` 边框卡，`.ev-finding-row` 全宽原生 button（hover `#2d3137`，focus-visible accent 内描边，`aria-expanded=true` 时 `.ev-chev` 旋转 90°）；`.ev-finding-body` 深 `#23262a`；`.ev-event` 左 3px 状态边；`.ev-kind-chip` 蓝字 chip；`.ev-mini-status` 10px 状态 icon + 字；`.ev-event-id` 9px mono；`.ev-fields` 两列 grid `72px minmax(0,1fr)`，`dt` mono 9.2px 灰、`dd` 9.7px 可断行（长 summary/message/evidence 换行、不截断）；存在 before/after/review 等对象时 `.ev-json` 只读 `<pre>`（max-height 140px 内滚）。`.ev-gap` 琥珀左条默认 / `.is-global` 灰蓝、`.is-other` 半透明；`.ev-gap-rel` 小 tag。`.ev-notrecorded` 虚线框灰字（明确「未记录（not recorded）」）；`.ev-missing` 淡红提示缺失引用（不编造）；`.ev-done` / `.ev-no-findings` 绿勾 + 说明；`.ev-unavailable` / `.ev-unmatched` 琥珀提示块（icon + 文案 + `.ev-error` mono 红 / 重试按钮 `.btn.btn-sm`）；`.ev-pending` 使用既有 `.fs-spinner`；`.mini-icon-btn.ev-refresh` 20px 图标按钮；`.ev-footnote` 9.3px 页脚（只读投影、不运行 agent / commands / 不重算 verdict）。全部沿用暗色 token / 现有颜色，不引入图片 / 字体 / 依赖；Inspector 宽约 270px，长 gap 文案会多行；内容多时右侧滚动（旧 Findings / 结构操作仍在下方）。

---

## 6. 验证与截图

### 自动化检查（本地临时脚本，未随仓库提交）

- `node --check studio/app.js` ✅、`node --check studio/demo-state.js` ✅（Node v26）。
- **无头 Edge（CDP，真实浏览器渲染）**：
  - 冒烟：`/api/state` 加载 → 15 卡片 / 4 分区 / 14 聚合边 / 9 问题；0 console error、0 exception。
  - 交互流 **165 项断言全过**（对本地契约 stub API + `file://` 离线模式；task-7 增加文件 / 桌面后同一回归脚本再次 165/165 全过，stub 的 `/api/file` 提供只读真实源文件）：真实鼠标点击选卡、展开 / 多选 / 提取对话框与校验、禁止 / 允许（Inspector 模式 → 点目标）、lock toggle、重命名对话框（含冲突校验）、`F2`、`Ctrl+Z`、HTML5 拖拽 `moveFile`、右键模块 / 边菜单、边 hover tooltip、编译（慢 stub 上看 loading 态）、4 任务 / 2 warnings 计划、`T04 dependsOn T03`、全部 6 种 op 的 **POST body 精确形状**、点击任务开 Prompt（markdown / 行号围栏着色）、复制 Prompt（stub clipboard 验证内容）、改动作后计划过期 / 重编译恢复、清空 / 撤销 / 删除、筛选 / Esc / 空状态、Problems 行点击定位与三种筛选、折叠 / 展开面板、quality.yaml 与 assessment.json 只读视图、树展开 / 点文件、菜单、帮助 dialog、编译失败保留旧计划 + 重试、`file://` 离线全流程（离线标 + mock 编译 + 无真实上下文的明确提示）、1440×900 无溢出。
  - **真实 Rust 后端端到端 31 项断言全过**：用当前 `target/release/atlas.exe studio` 跑在 `examples/polyglot-demo` 的临时副本上（task-7 后为端口 8767、含 `/api/file` 的当前构建，再次 31/31 全过），真实 `GET /api/state`；走 4 个手势（提取 / 禁止 / 重命名 / 锁定）→ 真实 `POST /api/compile` → `3 task(s) from 4 op(s), 1 warning(s)`；任务标题 / kind / scope / warnings 与 `src/structure.rs` 一致；打开 T03 看到**真实行号上下文**的 Prompt（`READ (line-numbered context)`、`md-lnref` 高亮、非 offline）；追加 allowEdge 后出现 policy warning、重编译 5 ops / 2 warnings 正确。
  - **task-7 文件编辑 + 桌面窗口：96 项断言全过**（真实 `atlas studio` 0.3.0 临时副本，端口 8767；在旧构建与 **重建版（每连接线程 + Host/Origin/Content-Type 校验）** 上各跑过一次，均 96/96；无头 Edge CDP）：
    - 文件：Project 树点文件名 → 真实 `GET /api/file` → textarea 内容 = 磁盘原文；line gutter 行数匹配；自动聚焦；打开文件同时选中 / 展开所属模块。
    - 编辑 & 保存：输入 → dirty（tab 点 / 工具栏未保存 / 面包屑 / 文档标题）；`Ctrl+S` 发 `POST /api/file`（**请求体精确为 `{path, content}`**）→ 真实回读磁盘 = 新内容、bytes 匹配、dirty 清除、toast、保存按钮禁用；未保存内容经过 Architecture / Prompt 标签往返后仍在（游标位置也恢复）。
    - 关闭：dirty 关闭弹 `#dlg-unsaved` → 取消保留 / 不保存丢弃且不改磁盘 / 保存写盘后关闭；clean 直接关。
    - 失败：保存 fetch 拒绝 → 红 banner + 保留内容 / dirty / 磁盘未变 → 恢复后「重试保存」成功；读取拒绝 → 错误态 + 重试加载成功。
    - 快速打开：`Ctrl+P` / 工具栏按钮 / 空态 / 过滤（`test_invoice` → 1；`invoice.py` 命中 2 且 app/billing 在前；`orders` 路径匹配）/ `Enter` / `Esc` / 鼠标点击。
    - 文件 chip：点文件名打开 tab；勾选框只勾选提取、不会打开文件；HTML5 拖拽仍生成 `moveFile`；文件 tab 与编译 / Prompt 标签共存（compile 仍 `1 task(s) from 1 op(s), 0 warning(s)`）。
    - 桌面（mock `window.__TAURI__.window.getCurrentWindow`）：`html.is-desktop`、按钮显示、`startDragging` 仅标题栏空白触发（按钮 / project-widget 不触发）、`toggleMaximize` + `isMaximized()` 驱动「最大化 ↔ 还原」icon/title、detail=2 mousedown + dblclick 只切换一次、`minimize` / `close` 调用、dirty 时 `confirm` 拒绝则不 close / 同意才 close。
  - **task-7 最终回归（重建后真实 API，端口 8767）：22 项断言全过**：真实键入（CDP `Input.insertText` 追加到已聚焦 textarea，输入后焦点仍在编辑器）→ Ctrl+S → `GET /api/file` 验证磁盘内容 + bytes → **整页刷新** → 重新从 Project 树打开文件 = 已保存编辑、状态 clean → 再键入 → 点 × 关闭 → 未保存 dialog（文件名 + 路径）→ `取消` 保留 tab / dirty 内容 → 再次 × → `不保存` 丢弃且磁盘仍是上次保存版本 → 重开无丢弃内容残留；浏览器模式 3 个窗口按钮 `#win-min / #win-max / #win-close` 都在 DOM 中但不可见（`#win-controls` computed `display:none`、`offsetParent === null`）；0 console error。测试后临时副本 `invoice.ts` 恢复为原文。
  - **真实 Tauri 桌面壳：16 项断言全过**：直接启动 `desktop/target/debug/autoatlas-desktop.exe`（Tauri v2 debug 构建，desktop-shell 的 19:54:50 产物，独立临时副本；`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9229` 经 WebView2 CDP 检查）。
    - 页面来自内嵌 server `http://127.0.0.1:4317/`、连接 `api`、`window.__TAURI__` 为 object；`html.is-desktop` 已加；`#win-controls` computed `display:flex`；三个按钮真实渲染在右上（逻辑视口 1600×1000，每个 46×28，x=1462/1508/1554，y=3），`#titlebar` 的 `data-tauri-drag-region` 已按 JS 主路径移除；初始 `#win-max` 标题「最大化」/ `#i-square`。
    - 点击真实 `#win-max` → 真实 `isMaximized()` 返回 `true`，WebView 视口由 1600×1000 变为 1707×1019（本机 150% DPI 最大化），按钮 title「还原」/ aria「还原窗口」/ `#i-restore` / `data-maximized=1`；再点一次 → `isMaximized()` false，视口回 1600×1000，标题 / 图标回「最大化」/ `#i-square`。
    - `Ctrl+P` 浮层列出 18 个文件 → `invoice.ts` → Enter → 真实 `file:ts/billing/invoice.ts` 可编辑标签载入 290 字符真实源码（截图 14）；`getCurrentWindow().close()` 后真实桌面进程退出（**close 实测生效**）。
    - **未在真实窗口内实际做的**：按住标题栏拖动 `startDragging()`、点最小化按钮、在真实 WebView2 中按 Ctrl+S 写盘 / dirty 关闭确认（这些交互的调用序列与状态由注入 mock API 的 96 项测试覆盖；真实 Chrome 的保存 / 刷新流程由 22 项与 96 项覆盖）。真实 exe 为 desktop-shell 的 debug 构建，早于 lead 的每连接线程修复；详细构建 / 权限见 `desktop/README.md`。
  - **长文件抽查：10 项断言全过**（真实 API；把临时副本的 `ts/billing/invoice.ts` 扩成 **6013 行 / 179,184 B**，测完恢复原文）：从 Ctrl+P 回车到 6013 行 textarea 填好并聚焦 ≈ **155 ms**；行号 gutter 6013 行、工具栏「6013 行 · 175 KB」；滚动 45000px 后 gutter `translateY(-45000px)` 精确同步；追加一行（触发行数变化 → 重建 gutter 文本）的同步 input handler ≈ **74 ms**，仍 dirty 且焦点留在 textarea；Ctrl+S 写入 ≈ **143 ms**，回读磁盘字节一致。实现要点：输入**不触发 `renderAll` / 不重建 textarea**，只增量更新 tab / 工具栏 / 面包屑；行数没变就只同步 gutter 滚动，行数变了才重建 gutter 的单个 text node；gutter 只做 `translateY`。数据仅供参考（本机 Edge headless）。
  - **task-7 离线 & 浏览器模式：16 项断言全过**：`file://` 打开文件 = 明确「离线演示：无法打开源文件」说明态（无 textarea、不伪造内容、提示 `/api/file` 与 atlas studio）；`Ctrl+P` 仍列 18 个文件并可开第二个不可用文件标签；关闭不需 unsaved dialog 并回退到相邻 tab / Architecture.atlas；画布 15 卡 / 14 边完好；浏览器模式无 `is-desktop`、`#win-controls` computed `display:none`、`window.__TAURI__` undefined。
  - **task-10 菜单 / 边栏 / 浮窗：147 项断言全过**（headless Edge CDP，1280×760，真实 `atlas studio` 8767；`polish-flow.mjs`）：
    - **菜单键盘**：真实点击打开 File 菜单 → `aria-expanded=true`、焦点落在第一项可用项；`↓` 跳过 disabled 到下一可用项、`↑` 返回、`End` 到末项、`Esc` 关闭并回焦触发按钮（`aria-expanded=false`）；触发按钮上 `↓` 打开并聚焦首项、`→` 在菜单栏间移动；菜单项 `role=menuitemcheckbox` + `aria-checked`。
    - **File**：保存当前文件（入菜单前键入 marker → 菜单保存 → `GET /api/file` 回读 = 原文+marker）、关闭当前标签（clean 关闭；无文件时 Save/Close 禁用）、重新载入状态（`/api/state` 再拉取 + toast）、导出 Studio 快照（拦截 `<a download>` 触发）、打开操作指南 / 快速打开。**Edit**：编辑器输入 → 菜单「撤销编辑器输入」→ 文本回原文且 dirty 清除 → 「重做编辑器输入」→ 文本恢复 → 再撤销；ops=1 时 Ops 撤销/清空/复制可用、编辑器项在非文件 tab 禁用；菜单撤销 Ops → pending 0。**View**：Project/Atlas/Problems 的 ✓ 与 `Alt+1/2/3` 提示正确、开关后重开菜单反映新状态；`Alt+1/2/3` 全局生效并可恢复；Problems/Atlas 菜单开关；树「折叠全部目录 / 展开全部目录」与头部 `#btn-expand-tree` / `#btn-collapse-tree`；`重置面板宽度` / `重置浮窗位置`。**Help**：v0.3.0 caption、关于 dialog（v0.3.0 + 引擎版本 + 项目 + 连接，无 v0.2 残留）。
    - **边栏**：拖 `#resizer-left`：拖动中宽度即变 ≈260（未释放已读到），释放后 260；`localStorage['autoatlas-studio:panel-widths']` 记录；刷新后 260 保持；`#resizer-right` 左拖 50 → 346（拖动中 / 释放后 / 刷新后均保持，两宽度并存）；双击左 / 右手柄分别回 200 / 296 且 localStorage 清除；左拖到最右被 clamp 到 `aria-valuemax`（430，编辑器仍可见、页面不横向溢出）、最左到 168；键盘 `→` +12 → 180、`End` max、`Home` min；View→重置面板宽度回 200/296；右栏 clamp 到 max 480 / min 236；`#btn-refresh-tree` 触发重新载入；展开全部 → 18 文件行，刷新后仍 18（tree-expanded 持久化）；折叠全部 → 0 行；打开 invoice.ts 后行 `is-selected`+`is-open` → 切 Architecture 仅 `is-open` → 切回文件 tab 又 `is-selected` → 关闭后两者清空。
    - **左右竖栏**：Project「开着未 active → 只激活 / active → 收起 / 收起 → 打开」；Problems「开着未 active → 激活（不折叠）/ active → 折叠 / 折叠 → 打开」；Architecture 回画布并 active；Inspector active → 收起右栏 / 再点打开；Atlas（plan）→ 打开并切「构建计划」、右栏 `aria-selected` 同步；右 rtabs 可点击切回 Inspector。
    - **浮窗**：快速打开拖动抓手 (+40,+24) 坐标变化、input 焦点保持、拖动后键入仍筛选（7 行）；关闭再开保留自己的位移；拖出右下 / 左上被 6px clamp；viewport 改 1100×700 后仍完整在视口内（≤1094 / ≤694）；双击抓手回默认居中；View→重置浮窗位置回默认。**rename**：拖标题 (+56,+36)、输入框焦点保留且能继续输入、双击复位、Esc 原生关闭、重开记住位移；**help**：有自己的位移（不继承 rename），拖动 (+34,+22)、重开记住、双击复位、头部 × 仍能关闭、Esc 关闭、1280×760 下整体在视口内（640px 高 + 内部滚动）；**extract** (+30,+18)、Esc；**about** (+26,+20)、双击复位、关闭；**unsaved** (+38,+26)、取消保留 dirty、不保存丢弃且磁盘未变、重开记住自己的位置；全部测试中 0 console error。
  - **task-10 Tauri 窗口菜单：21 项断言全过**（`polish-tauri.mjs`，注入 mock `window.__TAURI__.window.getCurrentWindow`，1280×760）：`is-desktop` + `#win-controls` 可见；菜单栏 6 组且顺序 file/edit/view/build/window/help（窗口在浏览器隐藏，见 task-7 的 96 项）；「窗口」菜单 3 项 + caption；点「最大化窗口」→ mock `toggleMaximize` 1 次、`isMaximized` 反映为 title 还原 / `#win-max` title 还原；重开菜单 label 变「还原窗口」；再点 → 第 2 次 toggle、title 回最大化；最小化 → `minimize`；关闭（clean）→ `close`；dirty 时 `window.confirm`：拒绝不 close、同意才 close；标题栏空白 `startDragging` 照常、project-widget / `#win-max` 不触发拖拽、`#win-max` 点击仍切换最大化；0 console error。
  - **task-10 后回归**：旧交互流 **165/165**；task-7 `file-flow` **96/96**、`final-reg` **22/22**（这两个脚本按新行为把“重载后点击树目录”改为“若已展开则不再点”，因为树展开状态现在会持久化；产品逻辑未为测试改动）；`real-flow` **31/31**；离线 **16/16**；`node --check studio/app.js` / `demo-state.js` 通过；smoke 0 console error。`viewports` 布局数字与 task-7 完全一致（1280×800 stageW 716 / canvasH 444；1440×900 876 / 544；1920×1080 1300 / 724）——负边距 overlay 手柄不改变默认布局；任务中所有新测试也在 **1280×760** 跑通（无页面溢出）。
  - 视口：1280×800、1440×900、1920×1080 均无页面滚动溢出（task-7 后与 task-10 后均验证）；1280×800 默认画布内容高度 444 = 可视高度（不需要滚动即可看到全部 15 个模块）；0 console error。
- **task-18 前端状态机（mock fetch，`rewrite-flow.mjs`）：80/80 断言**（stub API 8765 + 页面内包装 / 拦截 `POST /api/rewrite`；1280×800；74 项 API 模式 + 6 项 file:// 离线模式）：
  - **入口**：stub 编译 → 打开 T01 Prompt → `#btn-run-rewrite` enabled（`i-bolt` / `data-action="open-rewrite"` / title 含 `/api/rewrite`）；Build 菜单「执行改写…」enabled；`.prompt-head .btn-primary` 仍唯一为「复制 Prompt」。**file:// 离线**：按钮 disabled + title 含 本地引擎 / 离线；菜单项 disabled + hint「需本地引擎」；点禁用按钮不打开 dialog；离线编译 / Prompt / 其它功能正常，0 console error。
  - **dialog / a11y**：标题「执行 Auto Rewrite — T01」、只读 task id T01、`aria-labelledby/describedby` 指向存在、5 个 `label[for]` 齐全、打开即聚焦 agent 输入；默认 isolated / maxAttempts 3（min1 max20）/ runCommands false / warning/error/progress hidden；**task-10 浮窗拖动对新 dialog 生效**（标题拖 +28,+18 → 实际位移一致；双击复位）；取消关闭。
  - **localStorage / 校验**：键入 agent 命令写 `autoatlas-studio:agent-cmd`；关闭重开预填并全选；空命令被阻止并显示错误（无 POST）；输入后错误隐藏；`0` / `21` / 空 maxAttempts 被阻止（提示 1–20 整数）；有效输入隐藏错误。
  - **inPlace 警告 / dirty 阻止**：切 inPlace → warning 可见（含 直接改写当前项目源文件 / snapshot / 人工检查）且按钮变「确认原位运行」；切回隐藏。先打开 invoice.ts 追加文本 dirty → 回 Prompt 开 dialog → inPlace → dirty note 列 `ts/billing/invoice.ts` +「未保存」；点开始 → error 含「保存或关闭 / 未保存」、无 POST、非 busy、dialog 仍开；取消无副作用；丢弃 dirty 文件后恢复。
  - **200 passed（isolated）**：payload 键**恰好** `taskId, agentCmd, inPlace, maxAttempts, runCommands`（agentCmd trim、inPlace=false、maxAttempts=3、runCommands=true）；`Content-Type` / `Accept` application/json；恰好 1 次 POST；结果：绿色 passed 徽标 + 最终验证通过 + 隔离运行 chip、exitCode 0、attempts 1 / 3、finalVerdict PASS、finalBlocking 0、budget.exceeded false；changedFiles 列 modified `invoice.ts` + added `new-helper.ts`；runDir `.autoatlas/runs/studio-test-passed-1` + 复制按钮；summary 原文；**无** refresh box、`/api/state` 未再请求、plan/prompt 保留；结果视图获得焦点；关闭后回 Prompt tab。
  - **200 violation / exhausted**：violation → 红色徽标 + 检测到策略 / 作用域违规；policyViolations `quality.yaml`、outOfScopeFiles `ts/auth/session.ts`、stopReason `policy_tamper+scope_violation`、warnings、exitCode 1 / BLOCKED / finalBlocking 3 / finalAdvisory 1；exhausted → 橙色徽标、attempts 3 / 3、stopReason `attempts_exhausted`、最终 `尝试次数耗尽`。
  - **409 / 400 / 500 / 网络**：409 → 可见错误含「已有改写正在运行」+ 后端 error；仍 form、开始恢复可用、输入 / 模式 / maxAttempts 保留、只 1 次 POST（等 500 ms 无自动重试）；手动再点可成功（already_green 绿徽标）。400 →「请求无效：」+ 后端 error；500 →「服务端错误：」+ error；网络 reject →「执行改写失败：」+ message；都可保留值重试。
  - **慢响应 1400ms**：`.is-running` + `aria-busy=true`、progress 可见「正在执行 Auto Rewrite…」+ `0s` 计时格式、inputs / start / cancel / 头部 × 禁用、start「正在执行…」、页脚「不可取消」；**Esc 不关**；向 dialog 派发 backdrop click、对禁用取消 / × 调 `.click()` 均不关；仍只有 1 次 POST；响应后 result passed、busy 清除、关闭按钮出现。
  - **inPlace 200 passed + 刷新**：payload `inPlace:true, runCommands:false`；result passed；自动 `loadState(true)` 触发既有 confirm（日志含「重新载入将丢弃…」）；**取消** → 刷新条 `is-warn` + 「尚未刷新」、state 未动（prompt tab / task cards 仍在）、dialog 结果仍开；点 `#rewrite-reload-state`（confirm 接受）→ 「已重新载入项目状态」、plan / prompt 清空、architecture 可见、dialog 保留结果；关闭后 prompt tab 不再、architecture 可见。
- **task-18 真实 API E2E（`rewrite-e2e.mjs`）：38/38 断言** —— release `target/release/atlas.exe`（21:30:53 重建，含 `/api/rewrite`）+ **临时最小 fixture**（`%TEMP%/autoatlas-studio-tools/rewrite-e2e/repo`：`src/auth/client.js` import `../billing/invoice.js`、`src/billing/invoice.js`、`.autoatlas/quality.yaml` 的 forbidEdges src/auth→src/billing）；`atlas studio <tempcopy> --port 8768`；fake node agents：`fake-fix.cjs`（读 stdin，重写 scope 内 `src/auth/client.js`）与 `fake-tamper.cjs`（append `.autoatlas/quality.yaml` + 改 client.js）。**未用 `examples/polyglot-demo` 做 inPlace；只操作临时副本**。
  - setup：state api / 2 modules / gate BLOCKED；UI 选 src/auth → 禁止依赖 → 点 src/billing → pending 1 → 编译 → 点 T01 → Prompt tab → `#btn-run-rewrite` enabled；真实 `.autoatlas/prompts/T01.md` 存在。
  - **真实 isolated passed**：UI 填 `node "<fake-fix.cjs>"` → 开始 → 真实 badge passed（绿）；changedFiles 列 `src/auth/client.js`；summary 4136 chars 原文；runDir 真实 `.autoatlas/runs/studio-20261231-213231-…`；读盘 `run.json`：status passed、exitCode 0、mode isolated、changedFiles 含 `src/auth/client.js`、attempts 1；run 目录新增、`run.json` + `summary.md` 存在；**源文件仍是原始 import（隔离不改源）**；fake agent evidence：stdin 收到的 Prompt > 200 chars、cwd 在本次 run 的 workspace；无 refresh box；关闭后 Prompt tab 仍在。
  - **真实 isolated violation**：fake-tamper → 真实 badge violation（红）+ policyViolations 列表含 `.autoatlas/quality.yaml`；读盘 run.json：status violation、exitCode 1、policyViolations 含 quality.yaml、restored false；源文件仍原样。**记录**：此 run.json 的 `finalVerdict` 仍是 `PASS` / `finalBlocking: 0`（策略守卫在再次验证前终止）；UI 如实显示这些字段，但以 status 红徽标 / stopReason / violations 为准（见 §2.5 说明）。
  - **真实 inPlace + dirty 阻止**：UI 打开 `src/auth/client.js` 追加注释变 dirty → 回 Prompt → dialog → inPlace → warning + dirty note 列该文件 + 按钮「确认原位运行」；点开始 → 顶部红色 error「…保存或关闭未保存的文件：src/auth/client.js…已阻止提交」、非 busy、dialog 仍开、**run 目录数量未变（未 POST）**；取消；丢弃 dirty 文件。
  - **真实 inPlace + fake-tamper 违规 → 自动回滚**：confirm 接受；真实 badge violation（红）+ 文本含 `true（已回滚）` + 原位运行·in-place chip；读盘 `run.json`：mode in-place、status violation、**restored: true**、policyViolations quality.yaml；磁盘 `src/auth/client.js` 与 `.autoatlas/quality.yaml` **均恢复原文**（tamper 注释不存在）——真实回滚生效；新增 run 目录；自动 `loadState(true)` 走既有 confirm（「重新载入将丢弃…」→ 接受）→ 「已重新载入项目状态」、prompt tab / task cards 清空、architecture 可见、dialog 仍保留 violation 结果；关闭后 architecture、文件仍原样。0 console error。
- **task-18 后回归**（真实 release + 新的 `demo-copy5` polyglot 临时副本 8767；全部重跑）：旧交互 `flow.mjs` **165/165**；task-7 `file-flow.mjs` **96/96**、`final-reg.mjs` **22/22**；task-10 `polish-tauri.mjs` **21/21**、`polish-flow.mjs` **147/147**；`file-offline.mjs` **16/16**；`node --check studio/app.js` / `demo-state.js` PASS。task-18 新增的 dialog / prompt 按钮 / Build 菜单项 / `loadState` 布尔返回未破坏既有交互、浮窗拖动、编辑器与 Tauri 菜单。
- **task-23 编辑器可靠性状态机（stub，`reliability-flow.mjs`）：66/66 断言**（临时 `reliability-stub.mjs` 8769：在 `%TEMP%/…/reliability-repo` 的可写副本上实现真实 SHA-256、baseHash → 409、备份 / history / restore；1280×800；备份文件与磁盘内容都由 Node 侧逐字节核对）：
  - **保存带 hash**：GET stub `hash=sha256(bytes)`；打开 `.ft-history` 存在；首次保存（用 `window.__saveDelay=900` 延迟响应）→ busy「保存中…」+ 禁用，重复 Ctrl+S 两次不产生第二个 POST；请求 body 键**恰为** `baseHash,content,path`、`baseHash=sha256(原内容)`；成功后 disk=edit1、clean、dirty dot 消失、`被覆盖版本` 备份存在（1 个 .bak = 原内容）、toast「已保存 … · 上一版已备份」、仍只有 1 个 POST。第二次保存的 `baseHash=sha(edit1)`（= 上次响应 hash），备份最新 = edit1。
  - **400 / 重试**：编辑 → 注入下一次保存 HTTP 400 `{error:'simulated 400 bad save'}` → 红色 banner 含「保存失败」+ 后端 error；textarea 保留 edit3、仍「未保存」+ dirty dot、磁盘仍 edit2b、有「重试保存」；失败 POST 仍带 `baseHash=sha(edit2b)`；点 banner 重试 → 成功（同一 savedHash），disk=edit3、最新备份 edit2b、clean。**注意**：400/500/网络仍走 banner + dirty 保留；只有可解析的 409 冲突才进 `#dlg-conflict`。
  - **409 + 取消**：Node 写盘 extA + UI 本地 localA → Ctrl+S → dialog 打开：标题「磁盘文件已被外部修改」、path、base 短 hash=sha(edit3) 的 12 位+…（title 全文）、current 短 hash=sha(extA)（title 全文）、焦点在 `conflict-cancel`、`.dlg-head` cursor move、`aria-busy=false`、error hidden；textarea 仍 localA +「未保存」+ dirty dot；磁盘仍 extA、**无新备份**。`Esc` 关闭 = 取消：dialog 关、内容/dirty 保留、磁盘未动、焦点回 textarea、toast「已取消保存」；再次 Ctrl+S 仍是同一旧 baseHash → 再冲突（current 仍 sha(extA)）；点「取消」同理；共 2 次 409 POST、无成功保存、无新备份。
  - **409 → 重新载入磁盘版本**：再次 Ctrl+S → 冲突 → 点 `#conflict-reload`：dialog 关；textarea = extA、clean、save 禁用、dirty dot 消失、焦点回编辑器、toast「已重新载入磁盘版本」；选区 clamp ≤ 新长度；磁盘仍 extA。之后编辑 → 保存：`baseHash=sha(extA)`（= 冲突时的 currentHash）、disk=edit4、备份最新=extA → 证明 `savedHash` 已更新。
  - **再次 409（竞态）→ 手动覆盖成功**：extB + localB → Ctrl+S → 冲突 (current=sha(extB))；对话框打开期间再把磁盘改成 extB2 → 点「用我的内容覆盖」→ 后端 409：dialog 仍开、busy 清除、**current hash 显示更新为 sha(extB2)**、错误区「磁盘文件再次发生了变化（新的冲突）…不会自动重试」、按钮恢复；从点覆盖到此刻 **POST 恰好 +1**（baseHash=sha(extB)、content=localB），无循环重试；磁盘仍 extB2、无备份变化、textarea 仍 localB dirty。再点「用我的内容覆盖」→ 成功：disk=localB、textarea=localB、clean、save 禁用、焦点编辑器、toast「已保存 … 上一版已备份 · 已覆盖磁盘上的外部版本」；POST 再 +1 且 `baseHash=sha(extB2)`；备份最新 = extB2（被覆盖的磁盘版本）。继续编辑保存：`baseHash=sha(localB)`（= 覆盖响应返回的 hash）→ 备份最新=localB。
  - **覆盖出错 → 可重试**：冲突 (extC/localC) → 注入覆盖 POST 500 → dialog 不关、`#conflict-error` 显示「覆盖保存失败：… simulated 500 on overwrite。本地编辑仍保留…可重试」、`aria-busy=false`、三按钮 + 取消恢复可用、textarea localC + dirty 保留、磁盘 extC、无备份/无写入（POST 恰好 +1）；再点覆盖 → 成功（baseHash=sha(extC)），disk=localC、备份最新=extC、toast 含「已覆盖磁盘上的外部版本」。
  - **历史列表 / 选择 / 键盘**：`.ft-history` 打开 `#dlg-history`：「历史版本 — invoice.ts」、path、`.hist-row` 数 == API `backups` 数、顺序与 API newest-first 完全一致；每行 raw name（`YYYYMMDD-HHMMSS-…bak`）、解析出的 `YYYY-MM-DD HH:MM:SS`、`formatBytes` 值、`.autoatlas/backups/files/…` 路径、`aria-selected=false`；初始无选中、restore 禁用、hint 隐藏。点击目标行（内容=localB）→ `.is-selected` + `aria-selected=true` + restore 启用 + `将恢复：<name>`；`ArrowDown` 选中并把焦点移到下一行、`End` → 最后一行、`Home` → 第一行；重新点目标。
  - **恢复（无 dirty）**：点 `#history-restore` → dialog 关闭，textarea/磁盘 = 所选备份 localB，clean、save 禁用、焦点编辑器、toast「已恢复历史版本 …；当前版本已先备份」；恢复前先备份当前版本（备份数 +1、最新备份=恢复前 current localC）；请求日志显示 `POST /api/file/restore` body 恰为 `{path, backup:<name>}` 后跟 `GET /api/file?path=…`；下一次保存 `baseHash=sha(localB)`（= 恢复后 GET 的 hash）→ disk=edit6。
  - **dirty 时恢复**：本地 dirty → 打开历史 → 选目标 → 恢复 → `window.confirm` 文案含「未保存的本地编辑」「恢复历史版本会丢弃」；点取消（confirm=false）→ 无 restore 请求、dialog 仍开、textarea 仍 dirty 本地内容、磁盘未动。再 confirm=true → 注入 `POST /api/file/restore` 500 → `#history-error` 显示「恢复失败：… simulated restore boom。编辑器内容仍保留，未写入磁盘。」、dialog 保留行/选择、restore 按钮恢复可用、`aria-busy=false`、本地 dirty 保留、磁盘未动、confirm 已问 2 次；再点恢复 → 成功：textarea/磁盘 = 目标旧版本（本地 dirty 丢弃）、clean、save 禁用、焦点编辑器、confirm 共 3 次。
  - **另一文件（无备份）/ 加载失败重试 / 关闭**：Ctrl+P 打开 `ts/auth/session.ts`；注入 `GET /api/file/history` 500 → 列表内「无法读取历史版本：… simulated history outage」+ `#history-retry`，restore 禁用；点重试 → 空状态「还没有历史备份…」、restore 禁用、error 隐藏；「取消」关闭；再开按 Esc 关闭。仅有的 console 错误是浏览器对故意 409/400/500 的网络日志，无未捕获 JS 错误。
- **task-23 真实冲突 / 历史 E2E（`reliability-e2e.mjs`）：33/33 断言** —— 真实 release **22:10:10**（含 hash/baseHash/409/backup/history/restore）+ polyglot-demo 临时副本 `rel-copy1`（`atlas studio … --port 8767`）；外部改盘由 Node `fs.writeFileSync` 直接写临时副本 `ts/billing/invoice.ts`；UI 在 headless Edge 1280×800 真实键盘 / 点击；**只操作临时副本，未改 examples**：
  - 真实 GET：`hash=sha256(bytes)`、`bytes=290`、`path` 正确；history 初始 `[]`。Ctrl+P 打开 invoice.ts：textarea=磁盘、clean、save 禁用、`.ft-history` 在。
  - **真实保存 #1**：UI 追加 `// REAL local edit 1` → Ctrl+S → 成功；POST 为 `{path, content, baseHash: sha(orig)}`；磁盘=edit1、clean、dirty dot 消失、save 禁用；`.autoatlas/backups/files/ts/billing/invoice.ts/<name>.bak` 真实出现，内容=orig、`bytes=290`；toast 含「已保存」「上一版已备份」。
  - **真实 409**：Node 写 extA 到磁盘 + UI 本地 localA → Ctrl+S → `#dlg-conflict`：标题、path、3 按钮、焦点 cancel、`.dlg-head` cursor move；短 hash/title 分别为 sha(edit1) / sha(extA)；textarea 仍 localA +「未保存」+ dirty dot；磁盘仍 extA；**被拒的保存未写备份**（history 仍 1）。
  - **真实 a) 取消**：点 `#conflict-cancel` → 关、localA + dirty 保留、焦点编辑器、toast「已取消保存」；磁盘仍 extA、备份数未变。再次 Ctrl+S 仍 409。
  - **真实 b) 重载**：点 `#conflict-reload` → textarea=extA、clean、save 禁用、dirty dot 消失、焦点编辑器、toast「已重新载入磁盘版本」；磁盘 extA。再编辑保存 → POST `baseHash=sha(extA)`、disk=edit2、最新备份=extA → 证明 savedHash 已用 409 的 currentHash。
  - **真实 c) 覆盖**：Node 写 extB + UI localB → Ctrl+S（409）→ 点 `#conflict-overwrite` → 成功：dialog 关闭、磁盘=localB、编辑器 localB、clean、save 禁用、焦点编辑器；toast「已保存 …（382 B）· 上一版已备份 · 已覆盖磁盘上的外部版本」；POST 序列为 **冲突 POST `{content:localB, baseHash:sha(edit2)}` + 覆盖 POST `{content:localB, baseHash:sha(extB)}`**（恰好两次，无多余重试）；最新 `.bak` 内容=extB（被覆盖的磁盘版本），备份数 +1。再编辑保存：`baseHash=sha(localB)`（=覆盖响应返回 hash）、disk=edit3、最新备份=localB。
  - **真实 d) 历史恢复**：`.ft-history` → `#dlg-history` 行数=API、顺序=newest first、标题/路径正确；每行 name/解析时间/bytes/真实 `.autoatlas/backups/files/…` 路径；选中内容=localB 的备份 → `aria-selected=true`、restore 启用、`将恢复` hint；点恢复 → dialog 关、textarea/磁盘=localB、clean、save 禁用、焦点编辑器、toast「已恢复历史版本 …；当前版本已先备份」；备份数 +1 且最新 `.bak` 内容=恢复前 current edit3；请求日志证实 `POST /api/file/restore` body 恰为 `{path, backup:<name>}` + 随后 `GET /api/file?path=…`；再编辑保存 `baseHash=sha(localB)`（=恢复后 GET 的新 hash）→ disk=edit4。
  - **真实 dirty 恢复**：UI 追加 `// REAL DIRTY local before restore` → 历史 → 选目标 → 恢复 → 真实 `window.confirm` 文案含「未保存的本地编辑」「恢复历史版本会丢弃」；cancel → 无 restore 请求、dialog 仍开、本地 dirty 保留、磁盘 edit4；confirm ok → 恢复成功：textarea/磁盘=目标旧版本、clean、save 禁用、焦点编辑器、前后共 2 次 confirm。仅 console 条目为浏览器对 3 次真实 409 的网络日志，无未捕获错误。结束后 Node 把临时副本 `invoice.ts` 写回原文（备份留在临时副本）。
- **task-23 后回归**（全部重跑；真实 release 22:10:10 + 新的 `rel-copy2` 临时副本 8767 / stub / offline）：`flow.mjs` **165/165**；`file-flow.mjs` **97/97**（原 96 项 + 新增 1 项 GET 返回 sha256 hash 检查；并把保存 body 断言从 `content,path` 更新为 `baseHash,content,path` + `baseHash=GET hash` —— 产品行为按新契约变化，测试脚本同步改）；`final-reg.mjs` **22/22**；`polish-flow.mjs` **147/147**；`polish-tauri.mjs` **21/21**；task-18 `rewrite-flow.mjs` **80/80**；task-18 `rewrite-e2e.mjs` **38/38**（用 22:10:10 release 重跑：isolated passed、isolated violation、inPlace dirty 阻止、inPlace violation→restored=true 回滚 + 重载；真实 fixture 在临时副本）；`file-offline.mjs` **16/16**；`node --check studio/app.js` / `demo-state.js` PASS。task-23 的 `#dlg-conflict` / `#dlg-history` 也自动进入 task-10 的浮窗拖动集合（新增 dialog 的 `.dlg-head` cursor move 已在真实 E2E 校验）。
- **task-27 当前文件查找 / 替换真实 E2E（`find-flow.mjs`）：60/60 断言** —— 真实 release 22:10:10 + 新临时副本 `find-copy1`（`atlas studio … --port 8767`；1280×800；真实键盘 `Input.insertText` / 键盘事件 / 点击 + 真实 `/api/file` 保存、备份；大文件 fixture 在中途加入临时副本）。未改 examples：
  - **入口 / a11y / 焦点**：`.ft-find` enabled（i-search、title 含 Ctrl+F）→ 点击打开 `#file-find`（hidden=false、`role=search` + aria-label、focus `#find-input`、0 / 0、替换框空；labels、count `role=status aria-live=polite`、prev/next/替换按钮 disabled、case `aria-pressed=false`、msg 隐藏）；Esc 关闭 → 焦点回 `file-textarea`；textarea 内 `Ctrl+F` → `defaultPrevented=true` 打开 bar & focus find-input；打开/输入不 dirty（已保存、无 dot、无 ●）。
  - **输入 / 导航 / 大小写 / 空 / 无匹配**：真实键入 `invoice` → `1 / 3`、selection=match1、焦点仍在 find-input；Enter→`2 / 3`、Shift+Enter→`1 / 3`、first+Shift+Enter 环绕→`3 / 3`、last+Enter 环绕→`1 / 3`；next/prev 按钮同理；大小写 ON + 小写 `invoice` → `0 / 0` + 未找到 + 区分大小写提示、按钮全 disabled、selection 折叠、`.is-nomatch`；query `Order` case ON → `1 / 2`（仅精确 `Order`）vs case OFF → `1 / 9`；空 query → 0 / 0、按钮 disabled、无选区、无消息；`zzz_no_such_token_42` → 0 / 0 + 未找到提示 + 按钮 disabled + selection 折叠。计数随每次输入实时更新。
  - **替换当前**：query `invoice` → replacement `ledger`；第一次替换 → 内容 = 只在第一处 invoice→ledger 的期望串，列表显示 `未保存` + tab dirty dot + 标题 `●`、磁盘仍原文；计数重算 `1 / 2`、下一匹配被选中、msg `已替换 1 处`。把 selection 折叠到 0（不在匹配上）再点「替换当前」→ 从 caret 后找下一个匹配并替换；`1 / 1` 仅剩匹配选中、内容=第二处替换后的期望、仍 dirty、磁盘未动。Ctrl+S（焦点在 bar 内）→ 落盘成功：POST body `{content: expected2, baseHash: sha(orig), path}`；clean、save disabled、toast 已保存 + 上一版已备份；find bar / query / `1 / 1` 计数 / selection 保持；真实 `.autoatlas/backups/files/…/*.bak` 内容=orig。
  - **全部替换 / 字面量 / hash 链**：剩 1 个 invoice → 全部替换成 ledger → 期望内容、`0 / 0`、全部按钮 disabled、msg `已替换 1 处；没有更多匹配`、dirty、磁盘未动；保存 → POST `baseHash=sha(expected2)`（上一保存返回的 hash），磁盘=expected3；query `Order` case OFF `1 / 9` → case ON `1 / 2` → OFF `1 / 9`；query `order`、replacement `ord$&` → 全部替换：9 处全部改为 `ord$&` **字面量**（`ord$&Id` 存在、`$&` 未展开为匹配文本；内容无 `order`），`0 / 0`、msg `已替换 9 处；没有更多匹配`、dirty；保存 `baseHash=sha(expected3)`、磁盘=expected4；history 3 个备份。
  - **Esc / Ctrl+H / 切文件清空 / 不劫持其它输入 / 历史共存**：Esc 关 bar 回 textarea；textarea Ctrl+H → `defaultPrevented=true`、bar 开且 focus `#find-replace`（保留 query `order` / replacement `ord$&`、0 / 0）；Ctrl+P 切到 `session.ts` → bar 自动关、query/replacement 清空；切回 invoice → 仍关闭且内容 expected4 clean；Ctrl+F 打开为空 `0 / 0`；焦点在 `#module-search` 时 Ctrl+F **不打开** find bar（保持旧 module-search 行为），Ctrl+H 不 `preventDefault`（不劫持其它输入）；`.ft-history` 仍能打开 history dialog（3 行）并关闭，文件仍 clean。
  - **长文件性能**（临时副本新增 `ts/orders/large_fixture.ts`：5000 行、295,000 B≈288 KB；重新载入状态后打开）：输入 `needle` → `1 / 5000`、首个匹配选中、**4.4 ms**（页面内 `performance.now` 同步耗时）、clean；Enter → `2 / 5000`、3.9 ms；全部替换 5000 处 → `0 / 0`、**49.7 ms**、长度 305,000、dirty + tab dot、msg `已替换 5000 处…`；Ctrl+S → 磁盘 305,000 B 等于期望（无 needle 残留）、POST `baseHash=sha(原始大文件)`、clean、备份 toast；0 console error。仅测本机此环境，不代表所有机器性能。
- **task-27 后回归**（关键项全部重跑）：`file-flow` **97/97**；`reliability-flow`（stub，真实 hash/409/冲突/历史/恢复）**66/66**；`flow` **165/165**；`rewrite-flow` **80/80**；`file-offline` **16/16**；`polish-flow` **147/147**；`final-reg` **22/22**；`node --check studio/app.js` / `demo-state.js` PASS。task-27 未改保存/冲突/历史 API 或 `savedHash`/`baseHash` 逻辑；替换后的真实 `Ctrl+S` 已在上面的 find-flow 中验证，且 reliability-flow 的冲突/历史状态路径仍通过。task-18 `rewrite-e2e`、task-23 `reliability-e2e` 本轮未重跑（上一轮已 38/38、33/33；task-27 仅新增编辑器查找条与 input/scroll hook）。
- **task-33 审计证据链真实 E2E（`evidence-flow.mjs`）：36/36 断言** —— release **00:01:15**（含 `GET /api/evidence`，lead 重建）+ 新临时副本 `evid-copy2`（`atlas studio … --port 8767`；1280×800；真实网络 `/api/state` → `/api/evidence`；页面内注入 fetch 观察器 / 仅测试用的覆盖夹具模拟 unknown/not_run/缺节点/相关 gap/500/格式错，不改后端）。0 unexpected console error：
  - **数据流 / 徽标**：Page 启动脚本记录到 **GET `/api/state` 在前、GET `/api/evidence` 在后**（各一次、无 `run=`）；15 张模块卡全部有 `.mc-ev-badge`：4 blocked（各 `blocked` + count 2）、1 advisory（legacy + 1）、10 pass（无 count）；`ts/billing` 徽标状态文字 blocked、count 2、role=img、title/aria-label/卡片 aria-label 写「证据审计…blocked，2 个 finding（2 blocked，0 advisory）」；legacy 徽标 advisory + 1；`ts/auth` pass、title 明说「静态投影无 finding ≠ 行为已被测试」；无 unmatched。
  - **blocked Inspector（ts/billing）**：`#evidence-section[data-ev-section="ts/billing"]`：`.ev-status-badge` blocked、`.ev-sum-name` ts/billing、meta `2 个 finding / 2 条证据 / 1 个 gap`、无 confidence（v1 未设置）；2 个 finding 行均为原生 `<button>`、`aria-expanded=false`、`aria-controls` 指向存在且 `hidden` 的 body、`.ev-event` 2 个全部不可见；标题 `[cycles] Circular dependency` / `[boundary] Boundary violation`，状态 blocked；gap 1 条 `verification_incomplete` 标「全局」+ 真实 message（含 missingRequired=[] / evidenceComplete=false）；三个 `[data-ev-notrecorded]`（comparisons / before-after / review）显示「未记录（not recorded）· 暂无可对比快照」，**0 个 `.ev-json` / `.ev-snap`（无伪造 diff）**；旧 Inspector（.insp-name billing、旧 .finding-row 2、结构操作）仍并存。
  - **展开 / 证据字段**：点首 finding → aria-expanded `[true,false]`、aria-controls body 可见、1 条 evidence 可见：`#finding:F-b37203a1:static`、kind `static_finding`、status blocked、ruleId cycles、severity high、line 2、dimension architecture、evidence `ts/billing/invoice.ts:2 imports ../orders/order`、summary/message 含 Circular dependency、fingerprint 含 `cycle:ts/billing/invoice.ts`、sourcePath、provenance local、recorded true、timestamp；body 含 finding 节点 id / path / module；未实际存在的 command / agentExitCode / verdict / before / after 字段不显示、不编造。再次点击折叠（`[false,false]`、body hidden、0 可见 event）；「全部展开」→ 2 个 aria-expanded true、2 个 event 可见（第二条 boundary：ruleId boundary、severity high、evidence `ts/billing/invoice.ts:1 → ../auth/session (ts/auth/session.ts)`）；「全部收起」→ 全折叠；**真实 CDP Enter 键盘激活**聚焦的原生 finding button → aria-expanded true 且焦点回到同一 toggle（data-focus-key）。
  - **pass / advisory**：ts/auth → status pass、0 finding / 0 证据、无 finding 行、`.ev-no-findings` 明说「无 finding 节点 … 不等于行为已被测试」、仍显示 1 条全局 gap 与三项未记录；python/app/legacy → advisory、1 finding `[largeFile] Large source file`、展开后 evidence ruleId largeFile、severity medium、evidence `python/app/legacy/giant.py: 411 LOC`、status advisory。
  - **覆盖夹具边界**（仅测试页面内存里改响应，不改后端）：删除 `mod:ts/auth` → 该卡 `unmatched`「未匹配」虚线徽标 + 卡片 aria-label 写明未匹配；Inspector `.ev-unmatched` 解释 id/path/label 无对应（含 `mod:ts/auth`）且「不贴状态、避免错误归属」，无 `.ev-summary` / `.ev-status-badge`；其他 14 卡徽标照旧（15 个徽标，1 unmatched）；gaps/未记录仍显示。node.status `unknown` → 徽标/Inspector 文字 unknown、0 finding、不编造；`not_run` → 同理；新增 nodeId=`mod:ts/auth` 的 gap → 相关 gap 标「相关」、原 gap「全局」、hint/meta 显示「相关 1」；恢复 normal → pass / 1 gap。
  - **失败非致命 + 重试 + 格式校验**：覆盖 `/api/evidence` HTTP 500 `{error:'simulated evidence outage'}` → 15 个徽标全消失（不保留假证据）、warning toast 含「证据链未加载」「simulated evidence outage」「旧功能不受影响」、`#evidence-section .ev-unavailable` 显示错误 + 重试；旧 UI 仍完全可用（15 卡、选 ts/billing 后 `.insp-name` billing、旧 `.finding-row` 2、结构操作按钮存在）；把模式恢复后点重试 → 15 徽标回来、ts/billing summary 回 blocked、成功 toast「证据链已更新」；覆盖返回 `{kind:'not-evidence'}` → 被 schema 校验拒绝（无徽标、error 提 autoatlas.evidence v1、toast 未加载）→ 重试恢复。**离线**无 evidence 请求/徽标（file-offline 16、rewrite-flow offline 6 通过）。
  - **刷新 / 编译 hook**：点 `#btn-refresh-tree`（真实重新 `/api/state`）后再次观测到 `/api/evidence` 请求并恢复 15 徽标；选 ts/billing → 点 Inspector「禁止依赖」→ 点 ts/auth（生成 1 个待确认 op）→ 点 `#btn-compile` 成功进入 plan tab → 观测到新的 `GET /api/evidence`（`loadEvidence({silent:true})` best-effort）。B2 真实截图见 `29/30`。**说明**：该 E2E 的 compile 步骤把 op 应用到临时副本 `evid-copy2` 并新增了一个 boundary finding（仅临时副本；产生于截图后的最后一步，不影响 29/30 与 examples）。
- **task-33 后回归（真实 release 00:01:15 + 新临时副本 evid-copy3）**：`file-flow` **97/97**、`polish-flow` **147/147**、`final-reg` **22/22**、`file-offline` **16/16**；stub（临时测试 stub 加 `/api/evidence` 夹具路由，仅 `%TEMP%` 测试脚本，不入库）：`flow` **165/165**、`rewrite-flow` **80/80**（含 6 个 offline 检查）、`reliability-flow` **66/66**；`node --check studio/app.js` PASS。task-27 `find-flow` 已重跑 **60/60**（release 00:01:15 + 新临时副本 find-copy1；查找/替换条在 evidence 徽标/Inspector 增量后无回归；5000 行 fixture 本次为键入 14.8 ms / Enter 10.4 ms / 全部替换 112.5 ms，较上轮 4.4 / 3.9 / 49.7 ms 慢，可能与本机当时负载有关，仍远低于测试阈值）；task-18 `rewrite-e2e` / task-23 `reliability-e2e` 本轮未重跑（前轮 38/38、33/33；本轮已重跑 reliability-flow 66、file-flow 97、polish-flow 147）。**旧临时 stub 原本没有 `/api/evidence`**：按新前端契约给 `%TEMP%` 的 mock-server / reliability-stub 补了返回 `evidence-demo.json` 的只读路由后才重跑（真实后端无需此步）；未改仓库内任何非 `studio/**` 文件。
- 说明：这些脚本是本地一次性 CDP 驱动（`%TEMP%/autoatlas-studio-tools`；真实桌面验证通过 WebView2 的 `--remote-debugging-port`），不在此交付范围内；`studio/` 里没有测试依赖或构建产物。未安装 Playwright npm 包，浏览器回归用等价的无头 Edge CDP 脚本完成。

### 实拍截图（`studio/screenshots/`）

| 文件 | 内容 |
|---|---|
| [`01-overview-1280x800.png`](screenshots/01-overview-1280x800.png) | 默认态：真实后端 state；ts/billing 选中；Inspector 度量 + findings；Problems。JetBrains 风格总览 |
| [`02-pending-ops.png`](screenshots/02-pending-ops.png) | 4 笔待确认变更：提取 `ts/payments`（ghost 卡）、禁止 `ts/billing → ts/auth`、重命名 `ts/orders → ts/checkout`、锁定 java billing；展开文件、`→ 提取到` / `→ 移入` 标注、模式结束后的 tag、Inspector 待确认列表（自然语言 4 行） |
| [`03-build-plan.png`](screenshots/03-build-plan.png) | 真实 `POST /api/compile` 结果：summary、`本地引擎` 来源、warnings（LOCKED contract）、T01–T03 任务卡（id / kind / title / scope / dependsOn） |
| [`04-real-prompt.png`](screenshots/04-real-prompt.png) | 点 T03 后打开的 Prompt 标签：完整真实 `Atlas Task Card`，等宽 + 行号 + 软换行 + 标题着色 + 复制按钮（该图可见 T03 的任务卡在右侧高亮） |
| [`05-quality-yaml.png`](screenshots/05-quality-yaml.png) | 只读 `quality.yaml` 编辑器视图（YAML 语法着色）；同屏 legacy 模块的 finding 展开（message / evidence / remediation / fingerprint） |
| [`06-offline-demo-plan.png`](screenshots/06-offline-demo-plan.png) | `file://` 离线演示：琥珀「离线演示」、mock 编译结果、`离线模拟` tag 与脚注说明；未连接 API 时的完整可用形态 |
| [`07-offline-demo-prompt.png`](screenshots/07-offline-demo-prompt.png) | 离线 Prompt：明确写 `Mode: offline demo… Repository files were NOT read`，不伪造行号上下文 |
| [`08-file-editor.png`](screenshots/08-file-editor.png) | **task-7**：Project 树点 `invoice.ts` → 可编辑文件标签（真实 `GET /api/file`）：行号 gutter、等宽内容、`已保存`、中性禁用的「保存」、`定位`、面包屑「可编辑 · Ctrl+S 保存 · /api/file」；文件 tab 与 Architecture.atlas / quality.yaml / assessment.json 并列 |
| [`09-file-editor-dirty.png`](screenshots/09-file-editor-dirty.png) | 编辑后：tab 蓝点、工具栏琥珀「未保存」、面包屑 `● 未保存`、文档标题前 `●`、蓝色启用「保存」、gutter 行号实时增加到 14 行（内容只是未保存草稿） |
| [`10-unsaved-dialog.png`](screenshots/10-unsaved-dialog.png) | 关闭 dirty 文件标签的「保存对文件的更改？」原生 dialog：取消 / 不保存 / 保存；背景仍可见 dirty 指示 |
| [`11-quick-open.png`](screenshots/11-quick-open.png) | `Ctrl+P` 快速打开：输入 `invoice` → 7 / 18 个跨语言文件，命中片段高亮，basename 前缀优先（`invoice.py`），`↑↓ / Enter / Esc` 提示 |
| [`12-desktop-window.png`](screenshots/12-desktop-window.png) | 桌面模式外观（mock，1600×1000）：真实服务页面 + **注入的 mock `window.__TAURI__`** 触发 `is-desktop` 后截取，展示 46px 窗口按钮排版（浏览器自动化里的桌面样式验证用） |
| [`13-real-tauri-window.png`](screenshots/13-real-tauri-window.png) | **真实 Tauri 桌面窗口**：`desktop/target/debug/autoatlas-desktop.exe`（Tauri v2 + WebView2，1600×1000 @150% DPI → 2400×1500 PNG，WebView2 CDP 截屏）。真实 `isDesktop`、右上角最小化 / 最大化 / 关闭、真实嵌入 server 的 15 卡 / 14 边 / 9 findings、`Atlas Engine 0.3.0` |
| [`14-real-tauri-file-editor.png`](screenshots/14-real-tauri-file-editor.png) | **真实 Tauri 窗口中的可编辑文件标签**：`Ctrl+P` → Enter 打开真实 `ts/billing/invoice.ts`（290 B / 12 行，来自内嵌 server 的 `GET /api/file`）；工具栏「12 行 · 290 B · 已保存 · 定位 · 保存」、行号 gutter、等宽内容、窗口按钮都在同屏 |

| [`15-view-menu.png`](screenshots/15-view-menu.png) | **task-10**：1280×760 打开「视图」菜单——Project / Atlas 助手 / Problems / Architecture 的 ✓ 与 `Alt+1/2/3` 标注；折叠 / 展开全部目录、重置面板宽度、重置浮窗位置；菜单栏最右 `v0.3.0`；Project 头部 4 个按钮与 rails 可见 |
| [`16-sidebars-resized.png`](screenshots/16-sidebars-resized.png) | **task-10**：拖动分隔条后 Project=270 / 右栏=346（左侧分隔条 hover 的蓝色指示线可见）；快速打开 `invoice.ts` 后树自动展开到 `ts/billing/invoice.ts`（`is-selected` 蓝底 + 行尾蓝点）；文件编辑器与 Inspector 在更宽的侧栏中 |
| [`17-unsaved-dialog-dragged.png`](screenshots/17-unsaved-dialog-dragged.png) | **task-10**：把「保存对文件的更改？」未保存 dialog 的标题栏向右下拖动约 (+46,+30) 后（原居中位置在 1280×760 为 left 430 / top 290；截图为 left 476 / top 320）；背景文件仍 dirty，对话框未溢出 |
| [`18-window-menu-tauri.png`](screenshots/18-window-menu-tauri.png) | **task-10**：「窗口」菜单只在桌面模式出现——真实服务页面 + 注入 mock `window.__TAURI__`（1280×760）：6 组菜单、窗口菜单 最小化 / 最大化窗口 / 关闭窗口 + 「Tauri 桌面窗口 · 仅桌面版」；右上窗口按钮与 `v0.3.0` 同屏（mock 外观，不是真实 Tauri 窗口截屏） |

| [`19-rewrite-passed.png`](screenshots/19-rewrite-passed.png) | **task-18 真实 API**：临时 fixture 上用 `fake-fix.cjs` 跑的 **isolated passed**——真实 release 21:30:53 / 8768 / run `studio-20261231-213231-993900`：绿色 `passed` 徽标、exitCode 0、attempts 1 / 3、finalVerdict PASS、finalBlocking 0、changedFiles `src/auth/client.js`（M）、runDir、真实 summary.md 原文（4136 chars，含 command / mode / 耗时）；背景 Prompt T01 与任务卡 |
| [`20-rewrite-violation.png`](screenshots/20-rewrite-violation.png) | **task-18 真实 API**：isolated + `fake-tamper.cjs` 改 `.autoatlas/quality.yaml` → **violation**：红色徽标、exitCode 1、stopReason `policy_tamper+scope_violation`、policyViolations `.autoatlas/quality.yaml`、outOfScopeFiles、changedFiles（quality.yaml + client.js）、summary「…NOT ACCEPTED」；如实显示 run.json 的 `finalVerdict PASS / finalBlocking 0` 字段（见 §2.5 说明）。run `studio-20261231-213352-335400` |
| [`21-rewrite-inplace-dirty.png`](screenshots/21-rewrite-inplace-dirty.png) | **task-18 真实 API**：inPlace 选中 + 有未保存的 `src/auth/client.js` — 红色原位 warning、dirty note 列出该文件、按钮「确认原位运行」；点击开始后顶部红色 error「原位运行前请先保存或关闭未保存的文件…已阻止提交」，未发出 POST、无新 run 目录、dialog 仍打开可取消 |
| [`22-rewrite-inplace-restored.png`](screenshots/22-rewrite-inplace-restored.png) | **task-18 真实 API**：inPlace + `fake-tamper.cjs` → violation，读盘 `restored: true`；结果面板显示 `true（已回滚）`、changedFiles 0（无文件变更）、policyViolations quality.yaml、summary（真实 run `studio-20261231-213251-…`）；源文件与 quality.yaml 均恢复原文；背景可见自动 `loadState(true)` 后的 toast「已从 /api/state 重新载入项目状态。」与对话框仍保留结果 |
| [`23-rewrite-running-spinner.png`](screenshots/23-rewrite-running-spinner.png) | **task-18 mock 慢响应**（stub API 8765 + 1400ms 延迟；非真实 run）：运行中表单变灰禁用、进度条「正在执行 Auto Rewrite… 0s」+ spinner、开始按钮「正在执行…」、取消禁用、头部 × 禁用、页脚「正在执行… · 不可取消」；Esc / 遮罩 / 禁用按钮均不能关 |

| [`24-conflict-dialog.png`](screenshots/24-conflict-dialog.png) | **task-23 真实 API**：release 22:10:10 + polyglot-demo 临时副本 `rel-copy1`；先保存过本地改动（备份原版），再由 Node 外部改写磁盘、UI 再编辑 → `Ctrl+S` → 409 → `#dlg-conflict`「磁盘文件已被外部修改」：path `ts/billing/invoice.ts`、短 `本地保存所基于的 hash` / `磁盘当前 hash`（完整值在 title）、三项选择（取消 / 重新载入磁盘版本 / 用我的内容覆盖）、焦点在「取消」；背景工具栏仍「未保存」、dirty dot 在；磁盘未被写入、无新备份 |
| [`25-conflict-overwrite-saved.png`](screenshots/25-conflict-overwrite-saved.png) | **task-23 真实 API**：同一冲突点「用我的内容覆盖」→ 以 409 的 currentHash 重发 → 成功：编辑器 = 本地内容、状态「已保存」、dirty dot 消失、保存禁用；toast「已保存 ts/billing/invoice.ts（382 B）· 上一版已备份 · 已覆盖磁盘上的外部版本」；读盘确认被覆盖的 extB 版本已入 `.autoatlas/backups/files/…`（备份计数 +1） |
| [`26-history-dialog.png`](screenshots/26-history-dialog.png) | **task-23 真实 API**：点工具栏「历史版本」→ `#dlg-history`「历史版本 — invoice.ts」：4 个真实备份（`.autoatlas/backups/files/ts/billing/invoice.ts/…bak`），**最新在前**；每行 raw name、解析出的 `YYYY-MM-DD HH:MM:SS`、大小、`file` 路径；已选一行（蓝高亮 + radio 实心 + `aria-selected=true`），下方「将恢复：…（恢复前会先备份当前版本）」、「恢复此版本」启用 |
| [`27-history-restored.png`](screenshots/27-history-restored.png) | **task-23 真实 API**：恢复所选备份（382 B，内容为 localB）→ 当前版本先备份 → 重新 GET → 编辑器内容/磁盘 = 所选旧版本、状态「已保存」、dirty dot 消失、保存禁用；toast「已恢复历史版本 20261231-…-00.bak（382 B）；当前版本已先备份。」；备份计数 +1、最新备份内容 = 恢复前的 edit3 |

| [`28-search-replace.png`](screenshots/28-search-replace.png) | **task-27 真实**：release 22:10:10 + 临时副本 `find-copy1` 的 `ts/billing/invoice.ts`（1280×800，headless Edge 真实键入）：工具栏「查找」按钮；`#file-find` 查找框 `order`、计数 **`2 / 9`**、上一个 / 下一个 / `Aa`（case OFF）/ ×；替换框 `record` 聚焦 + 「替换当前」/「全部替换」；当前匹配（第 2 个 `order`，line 2 的 `orders` 词内）在**未聚焦的 textarea** 上有蓝色 `.file-find-hit` 高亮底块；文件仍「已保存」，未替换 |

| [`29-node-audit.png`](screenshots/29-node-audit.png) | **task-33 真实 `/api/evidence`**（release 00:01:15 + 临时副本 `evid-copy2`，1280×800 headless Edge；选 `ts/billing`，审计链默认折叠，Inspector 滚到顶）：15 张模块卡都有审计徽标 — 4 个 blocked（`blocked 2`）、1 个 advisory（`advisory 1`）、10 个 pass（含绿 pass 文字/勾）；右侧 Inspector：「审计证据链 · 只读 · /api/evidence」→ blocked 徽标 + `ts/billing` + `2 个 finding · 2 条证据 · 1 个 gap` + node `mod:ts/billing` + 全局缺口提示；「审计链 module → finding → evidence」两条折叠 finding（`[cycles] Circular dependency`、`[boundary] Boundary violation`，both blocked）；gaps 1 条 `verification_incomplete` 标「全局」；下方「前后对比 / 人审」出现 `未记录（not recorded）` 空态（截图底部截断部分在此滚动位置不可见）；旧 Findings / 结构操作仍在其下。 |
| [`30-evidence-chain.png`](screenshots/30-evidence-chain.png) | **task-33 真实**：同一次会话点开第一条 finding `[cycles] Circular dependency`，并把 Inspector 滚动到审计链：`aria-expanded=true`、chevron 旋转、body 显示 finding node `finding:F-b37203a1` / path `ts/billing/invoice.ts` / module `mod:ts/billing`；`.ev-event` 卡：kind chip `static_finding` + `blocked`、event id `finding:F-b37203a1:static`；`.ev-fields` 逐项显示真实字段（kind/status/summary/ruleId cycles/severity high/message/evidence `ts/billing/invoice.ts:2 imports ../orders/order`/fingerprint `cycle:ts/billing/invoice.ts|ts/orders/order.ts`/line 2/dimension architecture/sourcePath/provenance local/recorded true/timestamp 2026-12-31T16:10:09Z），没有的字段不显示。左侧画布仍显示所有审计徽标。 |

> 01–05 与 08–11 是在真实 `atlas.exe studio`（Rust 服务端）上截的；06–07 是 `file://studio/index.html` 离线模式；12 是真实服务页面 + mock Tauri 全局 API 的桌面模式外观；13–14 是真实 `autoatlas-desktop.exe` 窗口（WebView2 CDP 截屏，未经后期；窗口按钮 / 最大化真实生效见 §6）；15–17 是 task-10 在真实服务 + headless Edge（1280×760，真实鼠标/指针事件拖动）截的；18 是真实服务页面 + mock `window.__TAURI__` 的桌面模式外观（task-10 窗口菜单未在真实 Tauri 窗口内复测）。**19–22 是 task-18 在真实 release 21:30:53（`/api/rewrite`）的临时最小 fixture repo 上、用 fake node agents 跑出的真实运行结果（1280×800；不是 polyglot-demo，也非真实 AI agent；fixture 只有 2 个 JS 文件 + quality.yaml）**；23 是 stub API + 延迟响应的 mock（仅用于截运行中状态）。**24–27 是 task-23 在真实 release 22:10:10（file hash/baseHash/409/backups/history/restore）+ polyglot-demo 临时副本 `rel-copy1` 上，用 Node fs 外部改盘 + 真实 UI 编辑触发的真实结果（1280×800）**；备份文件真实存在于临时副本 `.autoatlas/backups/files/…`。为保护仓库，真实后端与桌面壳都跑在临时副本上；截图中的编辑草稿（09/17/21/24–27 等）没有写入仓库（测试结束时临时副本里的 `invoice.ts` / `client.js` 已恢复原文；rel-copy1 的备份保留在临时目录）。**28 是 task-27 在真实 release 22:10:10 + 临时副本 `find-copy1` 上，由 headless Edge 真实键入 `order` / `record` 并点 next 后截的定义状态（文件 clean、未替换；蓝色高亮为 `.file-find-hit` 当前匹配底块；`find-flow` 结束时 find-copy1 已被替换内容写入，仅临时目录）；其余 01–27 为前几轮截图**。**29–30 是 task-33 在真实 release 00:01:15 + 新临时副本 `evid-copy2` 上（headless Edge 1280×800，真实 `/api/state` → `/api/evidence`；无覆盖夹具）截于 `evidence-flow` 的 blocked 模块检查与展开 evidence 时；同一 E2E 随后另用 evid-copy2 跑 compile hook 才会新增 finding，截图时机文件/artifacts 为原始 demo；`evid-copy2` 只留在临时目录**。

---

## 7. 已知限制与后续

- **画布布局是确定性的分区列**，不是自由拖拽节点图：列内顺序跟 `projectMap.modules`；模块不能拖动改位（改的是文件归属 / 模块操作，不是画布坐标）。分区很多或模块很多时靠画布滚动；无缩放 / 小地图 / 框选。
- **跨分区依赖**（如 TS 文件 import Python 等，本示例没有）用卡片后方的高次曲线，可能被中间卡片遮挡一段；同区内超过轨数（内 2 / 外 3）时允许共用轨，边很多时可能重叠。tag 仅在与选中模块相关 / hover / 计数 >1 / 待确认时显示（普通 1 条引用边默认无标签）。边权按 import 数；同模块内部 import 不计。
- **分区 = 顶层目录**，不是语言适配器：若一个仓库同一顶层目录混多种语言，会按该目录第一个文件的语言给圆点着色；语言覆盖矩阵未单独展示。
- **finding ↔ 模块归因是前端启发式**（路径字符串出现在 fingerprint / message / evidence 中即算涉及）；极少数不写文件路径的 finding 可能只落到 `file` 的模块上。
- **没有 redo**（只有撤销最后 / 单删 / 清空）；没有操作持久化 / 命名蓝图 / 导出 ops 文件（可「复制待确认 Ops JSON」或「导出 Studio 快照」；重新载入会清空待确认项）。**没有多选模块**（只多选文件做提取）；没有合并模块、symbol 级操作；结构操作没有内联代码编辑——手动改源码走独立的可编辑文件标签（见下）。
- **`allowEdge` / `lockContract` 在新后端里只产生 warnings**，不生成代码任务——UI 如实显示，不自己造任务；空任务计划有专门说明。
- **离线 mock 的能力**：覆盖 6 种 op 的确定性排序 / 去重 / dependsOn / warnings，但不读源码，Prompt 不含 READ 上下文，也不探测 `package.json` 的 verify 命令（只给 `atlas gate .` 占位）；与真实 Rust 编译器不是同一实现，后端改动后需同步。
- **文件编辑器是轻量 textarea（不是完整 IDE）**：无语法高亮 / 自动缩进 / 括号匹配 / 多光标 / 文件内查找替换（在编辑器里 `Ctrl+F` 交给浏览器原生查找）；`Tab` 固定插两个空格，`Shift+Tab` 不做反缩进；textarea 会把 CRLF 规范化为 LF 后保存；2 MB 与“仅已存在 UTF-8 文件”的限制来自后端；保存是 last-write-wins（不检测外部同时修改、不合并）；同一时刻只挂载一个 textarea（每个打开文件的 content / 游标 / 滚动存在 `fileDocs`），切换不丢未保存内容，但**不持久化到 localStorage**（刷新 / 关页面有 `beforeunload` 提示，确认离开即丢失）；无自动保存；保存后不重跑 analyze，也不使已编译计划过期；新建 / 删除 / 重命名磁盘文件、二进制文件不在 UI 范围内。
- **快速打开范围**：只列 `projectMap.files`（不含 `.autoatlas/quality.yaml` / `assessment.json`、不含载入后新建或未收录的文件）；排序是简单的 basename 前缀 / 子串 → 路径子串 → 子序列打分，不是带索引的模糊搜索；无最近文件 / 符号跳转；关闭时恢复打开前的焦点（若仍在 DOM）。
- **桌面模式**：前端只负责检测 `window.__TAURI__.window.getCurrentWindow` 并调用 `minimize / toggleMaximize / isMaximized / startDragging / close`；无边框窗口、权限、内嵌 server 都在 `desktop/`（task-6）。本次既用注入的 mock API 在 Edge 中验证了调用序列（96 项），也真实启动了 `desktop/target/debug/autoatlas-desktop.exe` 经 WebView2 CDP 验证（16 项）：`is-desktop`、3 个按钮实际渲染、`#win-max` 真实最大化 / 还原（1600×1000 ↔ 1707×1019，`isMaximized()` 同步）、`Ctrl+P` 打开真实文件、`close()` 让进程退出。**未在真实窗口内实际执行**：按住标题栏拖动的 `startDragging()`、最小化按钮点击、真实 WebView2 中 Ctrl+S 写盘与 dirty 的 `confirm`（前两者的调用序列由 mock 测试覆盖；后两者由真实 Chrome 流程 + 真实 Tauri 读路径分别覆盖）。真实壳是 desktop-shell 的 debug 构建（19:54:50，早于 lead 的每连接线程修复）；权限 / 构建细节见 `desktop/README.md`。脏文件时 `#win-close` 会 `window.confirm` 拦截；Alt+F4 / OS 关闭是否触发 `beforeunload` 取决于 WebView2/Tauri，不保证出现自定义提示；`window.confirm` 是浏览器风格对话框，不是自定义 dialog。窗口按钮「还原」状态依赖 `isMaximized()`（若不可用则保持「最大化」文案）。双击最大化仅对标题栏空白（非交互元素）生效；`data-tauri-drag-region` 在 JS 主路径可用时会被移除，避免与 Tauri 内置双击最大化重复切换；若 `startDragging` 不可用则保留它作为兜底。
- **离线文件编辑**：完全不可用（无 `/api/file`），只显示说明；没有离线模拟文件内容或离线草稿编辑。
- **task-10 菜单**：编辑器「撤销 / 重做」用浏览器 `document.execCommand('undo'/'redo')`（Chromium 实测；只作用于当前文件 textarea；可撤销步数由浏览器决定，不是自建 undo 栈）；菜单的 Ctrl+Z 提示同时出现在「编辑器输入」（编辑态原生撤销）与「待确认变更」（非编辑态全局 Ctrl+Z），按焦点区分。新增 `Alt+1/2/3` 面板快捷键（对话框/快速打开打开时不响应；未跨浏览器验证，可能与部分系统/输入法 Alt 组合冲突）。浏览器级 `Ctrl+W`/`Ctrl+T` 未接管（「关闭当前标签」无快捷键，避免与浏览器冲突）。菜单弹层不能拖到屏幕外（自动 clamp）；菜单栏窄于最小支持宽度时会 `overflow:hidden` 截断，未做折叠 overflow 菜单；菜单项不可拖动排序。`View → 重置浮窗位置` 也只在当前会话语义内有效（见浮窗条）。
- **task-10 边栏 / 持久化**：面板宽度与树展开保存在 `localStorage`（key `autoatlas-studio:panel-widths` / `autoatlas-studio:tree-expanded`），是**全局的**（不按仓库或窗口区分，也不跨标签页同步 storage 事件）；隐私模式 / 禁用 localStorage 时静默退化为每次默认。宽度上限随窗口与另一侧栏动态计算（≈窗口 − rails 68 − 另一侧栏 − 编辑器 ≥300px）；窗口缩窄会把宽度 clamp 到新上限并保留 clamp 后的值（再次放大不会自动恢复原宽度）。分隔条仅指针拖拽 / 键盘调节（不支持 Enter 进入拖拽模式，无拖拽宽度 tooltip）；无“按仓库记忆宽度”。Project 头部刷新会走 `loadState(true)`——有 ops / 已开文件 tabs / dirty 时会先 `window.confirm`（与文件菜单「重新载入状态」相同）。树展开持久化不知道目录是否仍存在（被删目录的 stale key 只占存储，不影响渲染）。
- **task-10 浮窗拖动**：仅支持指针拖动标题栏（没有键盘移动浮窗的方式；双击复位 / View→重置浮窗位置可用鼠标或键盘菜单触发）。偏移只存在**当前页面会话**（不写 localStorage；刷新后全部回默认居中）；每个 dialog 按 `id`、快速打开按 `'quick-open'` 分别记忆，所以不同浮窗位置不串；同一页面重载会重置。拖动过程中位置始终 clamp 到 6px 视口边距；窗口 resize 会再 clamp 当前打开的浮窗；但如果拖动后对话框**内容变高**（例如校验错误出现）可能贴近底边 / 溢出——此时可再拖或双击复位。窗口比对话框还矮时 clamp 会优先保证顶部 / 左侧可见（dialog 自带 `max-height` + 内部滚动；帮助 dialog 限高 `min(640px, 100vh−32px)`）。触屏只按 Pointer Events 实现、未在触屏真机验证；对话框堆叠（正常 UI 不会同时开两个）时各自独立拖动。标题栏内输入 / 按钮不会触发拖动，因此快速打开必须用左端 `.qo-grip` 或图标 / 空白处作为抓手（输入框占满标题栏主体）。
- **task-10 未复测的真实桌面项**：真实 `autoatlas-desktop.exe` 的 `is-desktop` / 3 个窗口按钮 / 真实最大化 / `close()` 已在 task-7 验证；task-10 的「窗口」菜单（最小化 / 最大化·还原 / 关闭）只在 mock `__TAURI__` 下验证 21 项（当时有其他桌面实例在运行，未去干扰）；窗口菜单与窗口按钮共用 `tauriWindow` / `tauriIsMaximized` / `closeTauriWindow`。另外，真实 Tauri 窗口中的“菜单栏是否出现窗口组”依赖 `html.is-desktop`（mock 已验证：浏览器隐藏、桌面显示 6 组）。
- **task-18 执行改写（Auto Rewrite）**：完全依赖本地引擎的 `POST /api/rewrite` 与用户提供的外部 agent CLI；Studio **不内置、不验证、不安装** agent，命令作为 shell 字符串执行是用户的责任；离线 `file://` / demo 模式按钮与菜单禁用（说明需本地引擎）；入口只在打开的 Prompt 标签头（构建计划任务卡里没有），无快捷键；Build 菜单项需要「当前有 Prompt 任务」才启用。
  - **同步阻塞 / 无流式进度 / 无取消**：POST 直到整次 rewrite 完成才返回（可能数分钟）；UI 只有 spinner + 已用时计时，不展示每次 attempt 的实时输出（`attempt-*.log` / `outputTail` 要等完成或另看 run 目录 / 服务端终端）；没有取消 API。运行中关闭 / 取消 / 头部 × 禁用，Esc / 遮罩被阻止——**关闭页面或刷新也不会停止服务端运行**，只是丢掉本页等待与结果（可到 `.autoatlas/runs/` 查看）；`fetch` 没有前端超时 / AbortController；网络错误后无法知道服务端是否仍在跑（若仍在跑，再点开始会得到 409）；后端 500 时若有 runId 不会展示部分结果。
  - **表单能力边界**：`maxAttempts` 1–20、`runCommands` 可设；`timeoutSecs` / `maxTotalSeconds` / `maxChangedFiles` / `noBaseline` / `allowOutOfScope` / `runId` 不可在 UI 设置（前端不发送，使用后端默认 / CLI 或 API 直接调用才可改）；`agentCmd` 必填（不回退 `ATLAS_AGENT_CMD`）；结果面板 `changedFiles` 只列前 40 个（更多提示见 run.json）、summary 是纯文本 `<pre>` 不渲染 Markdown、不展示 `outputTail`、`attempts` 只显示数量不逐条展开、`budget.exceededBy` 只在 `exceeded:true` 时显示；无「打开 run 目录」「复制 summary」按钮（只有复制 runDir 路径）；无运行历史列表 / 重新运行按钮（重新打开入口重新填）。**`run.json` 的 `finalVerdict/finalBlocking` 原样显示**：真实 violation run 可能仍是 `PASS` / 0（策略守卫在再次验证前终止）——请以红色 `status` 徽标、`stopReason` 与 `policyViolations` 为准（见 §2.5）。
  - **原位运行风险**：`inPlace` 会真改源项目文件；前端只在提交前检查 Studio 内部 `state.fileDocs` 的 dirty 文件 tab（有则阻止、不发 POST），**不检测**外部编辑器改动或未在 Studio 打开的文件——建议先 `git status` / commit。回滚由后端 snapshot 负责，仅失败 / 违规 / 超预算时尝试（`restored: true` 才生效）；**`passed` 成功后不回滚**，需人工检查 diff。成功后自动 `loadState(true)`：仅有 ops / 打开的标签 / dirty 时弹既有 confirm；取消后刷新条变黄并提示「尚未刷新」，需点「重新载入项目状态」或文件菜单重载，否则画布 / 打开的文件仍是旧内容；自动 confirm 的文字是通用的「重新载入将丢弃…」，并未专门说明 rewrite 已改源文件（warning 已在开始前给出）。隔离模式不改源、不刷新 `/api/state`；结果 workspace **不会**自动合入源项目（需自行取用 `.autoatlas/runs/<runId>/workspace`）。
  - **可访问性**：native dialog + `aria-labelledby/describedby`、`role=alert` 错误区、`role=status` 进度区、结果视图 `aria-live=polite` 并在成功 / 出错后把焦点移入结果或保留在表单（错误区在顶部，不滚动即可见）、5 个 label 关联、运行中 Esc 只给 toast；未做真实屏幕阅读器走读；浮窗拖动仍只支持指针（同 task-10）。
  - **测试覆盖边界**：真实 E2E 用最小合成 fixture（2 个 JS 文件 + forbid rule）与 fake node agents —— 不是大型 polyglot 项目、也不是真实 LLM agent；真实 API 覆盖 isolated passed / isolated violation / inPlace dirty 阻止 / inPlace violation 自动回滚 + 刷新。`exhausted`、`budget_exceeded`、`already_green`、`runCommands:true`、`maxAttempts>1` 的重试流程、409 并发、400/500 的真实后端响应由 mock fetch 验证 UI 状态映射（真实后端相应行为由 Rust 测试覆盖）；真实 409 并发未在 UI 上重放。`runCommands` 真实执行外部验证命令的回传结果未在真实 E2E 中触发（payload 只验证勾选 → true）。
- **task-23 保存冲突 / 历史版本**：
  - **冲突检测只在保存时发生**：没有文件 watcher / 轮询 / 自动重读；文件一直 clean（未编辑）时外部修改不会主动提示——必须先编辑再保存才会得到 409；`savedHash` 只随 GET / 成功保存 / 冲突重载 / 历史恢复更新。真实后端 GET 总带 `hash`；若在无 hash 的旧 stub / 旧后端上（测试兼容），保存会省略 `baseHash` → 该环境没有冲突保护。只识别带字符串 `currentHash` + `currentContent` 的 409；其它 409 / 非 JSON → 普通保存失败 banner。
  - **冲突无合并**：没有 diff 视图 / 三方合并 / 逐行合并 / 自动合并；选择只有整文件级的 取消 / 用磁盘 currentContent 重新载入 / 用当前编辑器内容覆盖（以 409 的 currentHash 重发）。`用我的内容覆盖` 是一次显式的暗红按钮点击（对话框内红色说明列出后果），没有额外 `confirm`。覆盖成功前先把被覆盖的磁盘版本写入备份（可在历史版本找回），但覆盖动作本身没有额外撤销。
  - 竞态二次 409：只更新对话框（新 hash / 新 currentContent / 错误提示），**不自动重试**；用户须再点覆盖或改为重载。覆盖 busy 时按钮 / × 禁用、Esc / 遮罩被阻止，失败（400/500/网络）显示在 dialog 内可重试；若覆盖在途时编辑器内容被外部脚本改动（正常 UI 被 modal 阻止），用的是点击时读到的 `doc.content` 快照。普通保存 busy 由 `doc.saving` 防重复（Ctrl+S / 按钮 / 菜单都守卫），回执只确认发出的 `sent`；期间新输入仍 dirty（后续保存用新 hash）。
  - **取消 / Esc / × / 遮罩** = 不写盘，local content + dirty + savedHash 全保留；无任何本地撤销栈可回滚「重新载入磁盘版本」丢失的本地编辑（除非此前保存过另有备份）；重新载入光标记为 `clamp(旧 selection)`、滚动位置保留（近似，不保证行级视觉锚点）。若冲突 doc 不是当前活动 tab（例如从非活动文件的未保存关闭流程进入保存），reload/overwrite 仍更新该 doc 并刷新 tabs；焦点回编辑器只对活动 `file:` tab 生效，此边缘路径未专项实测。
  - **历史版本**：备份仅由后端在真实覆盖前生成（每文件最多 20 个）；从未被改写 / 本功能之前保存的文件没有历史；UI 不主动创建备份。列表只有 `name / bytes / file`：没有备份内容预览、diff、删除、批量恢复、分页（一次全量、最多 20）；时间从文件名解析（服务器本地时区、无时区；不符合格式只显示 raw name）；历史 dialog 打开期间无法保存，不实时刷新（重开时重取）。历史按钮只在 ready 且 `connection==='api'` 时出现（loading / error / unavailable 状态没有）；无快捷键 / 菜单入口。
  - **恢复**：仅当 Studio 内 `fileDocIsDirty(doc)` 为真时才 `window.confirm`（浏览器原生弹窗，不是暗色 dialog、不可拖动）；不检测外部编辑器脏状态。**若 `POST /api/file/restore` 成功但随后 `GET /api/file` 失败**：磁盘已恢复、UI 显示「恢复失败：恢复已写入，但重新读取失败…」，编辑器保留旧内容与旧 savedHash；此后保存会 409，可走「重新载入磁盘版本」。恢复失败（400/500/网络）保留内容/选择可重试。恢复后 `savedHash`=重新 GET 的 hash、`savedContent`=content、clean。并发写由后端以内部 current hash 保护；restore 的错误在 UI 一律显示为「恢复失败」文字（不弹冲突对话框）。恢复成功先备份当前磁盘版本（`unchanged:true` 时不产生新备份）。`busy` 期间取消 / × / 列表行 / Esc / 遮罩都禁；`restore` 后 GET 失败不会自动重试。
  - **可访问性**：两个新 dialog 均原生 `<dialog>` + aria-labelledby/describedby、错误 `role=alert`、历史列表 `role=listbox`/`option` + `aria-selected`、方向键 / Home / End；未做真实屏幕阅读器走读；dirty 恢复确认是 `window.confirm`（不随暗色主题、不可拖）；冲突 dialog 初始焦点「取消」，取消/重载/覆盖成功后焦点回 textarea；关闭（×/Esc/取消）无额外焦点环断言；`.cf-overwrite` 为暗红普通 button（非 `.btn-primary`）。浮窗拖动仅指针（同 task-10）。
  - **测试边界**：stub 66 项覆盖 hash、baseHash、400、409、竞态二次 409、覆盖 500、同保存 busy 防重、历史列表/键盘/恢复/脏确认/恢复失败/空/加载失败重试；真实 E2E 33 项只覆盖 `ts/billing/invoice.ts`（polyglot-demo 临时副本），外部修改由 Node `fs.writeFileSync` 模拟；未实测其它文件类型 / 接近 2MB / 非 UTF-8 / 多标签同时保存 / 后端 20 个上限淘汰；真实 E2E 未触发竞态二次 409、400/500 覆盖错误、恢复失败、空历史、键盘列表选择（这些由 stub 状态测试覆盖）。真实后端上 `savedHash` 更新是通过**下一次保存请求的 `baseHash`** 间接验证（UI 不展示 savedHash 值）；真实 E2E 的备份名/内容/新增计数由 Node 直接读临时副本校验。真实 E2E 结束时把 `rel-copy1/ts/billing/invoice.ts` 写回原文（备份只留在临时副本）。
- **task-27 当前文件查找 / 替换**：
  - **范围**：只搜当前打开的 `doc.content`，**字面量、非正则**、非重叠（`aa` in `aaaa` 是 2 个）；find / replace 输入是单行 `<input>`，不能输入换行（无多行 / `\n` 查询）；无正则、全词 / 整字边界、多文件 / 全项目搜索、搜索历史、全量匹配高亮叠层（只有当前匹配的 `.file-find-hit` 底块）。大小写不敏感用 `toLowerCase()` 做索引（极端 Unicode 折叠后长度变化的字符如 `İ` 未特殊处理；非 locale-aware）。`Ctrl+F` 不再调用浏览器原生 find（file editor ready 时）；未 ready / 离线 unavailable 时 `.ft-find` 不渲染、`Ctrl+F` 退回旧的 module-search 行为（离线不可编辑文件没有查找）。`Ctrl+F/H` 仅在无 dialog / 快速打开、且焦点不是其它 input / textarea 时拦截；焦点在 `#module-search` 等其它输入时不被劫持（`Ctrl+H` 会让浏览器按原生行为处理）——这是有意的“不劫持其它输入”。quick-open 的输入框 / 各 dialog 内不处理。
  - **焦点与原生选区**：键入时焦点保持在 `#find-input`；`findSelectRange` 会短暂 `ta.focus()` + `setSelectionRange` 显示原生选区后，把焦点与 caret 精确恢复到原 find/replace 输入框。这可能在部分浏览器 / 屏幕阅读器上造成焦点事件抖动（只在 Chromium headless 测过）；`Enter` / `Shift+Enter` 在 find 输入框内保持焦点不跳；在 replace 输入框内 Enter = 替换当前、Shift+Enter = 上一个（额外 convenience，未在原要求中）；Esc（find bar 内或全局）关闭并回编辑器；点击按钮后焦点可能在按钮上。`setSelectionRange` 不派发 input，不 dirty。`.file-find-hit` 底块是**近似对齐**：用 canvas 按当前 computed font 测等宽、固定 line-height 20px、textarea padding / scroll 计算；tab 按 tab-size 2 近似为 2 格，字体回退 / 浏览器缩放 / 非整数像素、极长行横向滚动时底块可能偏差 1–2px（原生选区仍由 setSelectionRange 设置）；只主动纵向滚动到匹配行（横向交给浏览器 / 可能需手动）。当前匹配滚出视口时底块隐藏。只高亮当前匹配（非全部匹配）。
  - **替换语义 / 撤销**：直接赋 `ta.value` 并同步 `doc.content`（不调用 `execCommand`、不建自己的 undo 栈）；替换前的原生 Ctrl+Z 历史可能失效 / 被重置，**Ctrl+Z 不保证撤回替换**，替换后请用保存 + 历史版本 / 手动核对（历史版本中旧磁盘版本仍在；当前未保存的替换内容不在备份里）。替换只改内存内容，不写盘；dirty 由 `content !== savedContent` 决定（若替换回与磁盘相同内容则回到 clean），`savedHash` 不动；`doc.bytes` 仍显示上次加载 / 保存值直到再次保存（与手工输入一致），行数 gutter 会更新。保存 / 冲突 / 历史版本对话框流程沿用：Ctrl+S 带旧 `savedHash` 作 `baseHash`；若磁盘被外部改仍会 409 → 冲突对话框处理；reload / restore 重挂载时若查找条仍打开会按新内容重算匹配。替换全部用非重叠匹配 + 字面 replacement 拼接（不展开 `$&` / `$1`；replacement 与 query 相同也照样算一次，会提示 `仍有 N 处匹配`）。替换当前：当前 selection 必须**恰好等于**某个匹配（start+end）才替换它；否则从 `selectionEnd` 之后找下一个匹配选中并替换（循环回绕）；替换后选替换位置之后的下一匹配（无则回绕到首个；若 replacement 自身含 query，会重新匹配到内容并可能再次选中它们，用户需注意可能重复替换自己插入的文本——未做“跳过 replacement 内新匹配”的智能排除）。全部替换后若出现新匹配（replacement 含 query）同样如实显示 `仍有 N 处匹配` 并选首个。空 query / 无匹配时 no-op。
  - **状态清理**：切到其它 file tab / 非 file tab / 关闭或重载状态 → 自动关闭查找条并清空 query / replacement / caseSensitive（`syncActiveView` + `renderFileView`）；同一文件按 Esc 关闭则保留 query（再次 Ctrl+F 重开同一文件会带回并定位首个匹配）；同一页面会话内跨文件不复用。重新打开同名文件后（未切换到别处时）可能复用旧 query；文档 reload / 历史恢复导致 textarea 重挂载时，若 bar 仍开则匹配按新内容重算（此组合未单独 E2E）。`findState.msg`（已替换… / 未找到…）保持到下一次查询 / 导航 / 输入；编辑 textarea（原生输入 / undo 事件）时只重算计数，不抢选区。查找条处于文档流，打开会使编辑器可视高度变矮（textarea 滚动位置保持；性能 / 布局见下）。
  - **性能**：本机 (headless Edge) 5000 行 / 295,000 B≈288 KB：键入 `needle` → 5000 匹配计数 4.4 ms、Enter 3.9 ms、全部替换 5000 处 49.7 ms（页面内 `performance.now` 同步耗时）；仅此环境 / 此文件类型 / 单次测量，不代表所有机器或接近 2MB 上限的文件；replaceAll 每次都整串重建 + 重新计算匹配，超大文件 / 极多匹配可能变慢或占内存。`findUpdateHit` 每次选中会从内容起点数换行到匹配位置（O(match offset)）——对 5000 行测试可接受，极大文件靠后匹配可能增加导航耗时。
  - **测试边界**：真实 E2E（60 项）覆盖上述主路径 + 5000 行 fixture（仅临时副本 `find-copy1`，结束后未清理该副本）；无单独 stub 语义测试；未测 Firefox / Safari / 真实屏幕阅读器 / 触屏 / IME 输入 / 缩放；未测极长单行横向滚动、tab 缩进文件、CRLF-only 文件、多光标等；`Ctrl+Z` 撤回替换行为未作为通过项断言（仅记录可能不可用）；历史恢复 / 冲突重载与查找条同时打开的组合未 E2E（仅代码路径）；task-18 `rewrite-e2e` 与 task-23 `reliability-e2e` 本轮未重跑（上一轮通过；本轮跑了 reliability-flow stub 66 与 file-flow 97 等回归）。无全项目搜索 / 跨文件替换（未改范围）。
- **task-33 审计证据链 / 模块审计徽标**：
  - **只读取默认 audit bundle**：UI 只请求 `GET /api/evidence`（**不带 `?run=`**，无 run / attempt 选择器）。因此 `--run` 才会出现的 attempt 节点、`attempt_sequence` comparisons、attempt evidence 不在 UI 中；root（gate_verdict / command_check）与 synthetic module `module:synthetic:unassigned` 也不在模块 Inspector 中显示（root 的证据仍只在上方 gate/BLOCKED 与旧 UI；无归属 finding 不会错贴到任何真实模块）。当前 demo：25 节点 / 10 evidence（gate 1 + static 9）/ 1 gap / 0 comparisons；模块间无 synthetic。`unknowns[]` 未在 Inspector 渲染（仍是 assessment 的字段；只在 README/CLI 可见）；`confidence` 仅在字段存在时显示（v1 预留未设置 → 不显示）；`review` 无真实数据（仅当字段存在时只读 JSON）。
  - **未做 B3 / 对比**：`comparisons[]` 为空 / `node.before`/`after` 缺 / `node.review` 缺 → 明说「未记录（not recorded）」「暂无可对比快照」；**不生成 file diff、不推断前后变化、不伪造人类审阅**。代码对非空 `comparisons`、存在的 before/after/review 有只读 JSON 渲染分支（不计算差异），但真实 v1 数据没有这些字段 → **该分支未 E2E 验证**；真实 run bundle 的 attempt 比较从未被此 UI 请求。这是 B3 后续范围。
  - **徽标映射与限制**：按 `evidence module node.id === 模块 id` → `node.path === module path` → `node.label === module path`。按 path 匹配时若未来出现重复 path 节点取首个；evidence 中没有对应节点 → `unmatched`「未匹配」（虚线）而不是猜一个状态；多出的 evidence 模块节点（含 synthetic）没有画布卡，不显示。徽标显示节点原始 `status` 文本（blocked/advisory/pass/unknown/not_run）；未知的其它 status 字符串用灰蓝兜底样式 + 原文本（data-ev-status 原样）。finding 数 = 模块节点 `childIds` 中实际解析到 `kind=finding` 的节点数（不是所有子节点、不是旧 assessment 的 flag 计数）；证据事件数 = 这些 finding 的 `evidenceIds` 能在 `evidence[]` 解析到的唯一 id 数。找不到的 evidenceId 在展开内以 `.ev-missing` 淡红说明（不编造事件）。徽标放在 `.mc-head` 占横向空间：带旧 `.flag-badge` 的 blocked/advisory 长名模块可能 `.mc-name` 显示省略号（`.mc-path`、`title`、`aria-label` 仍有完整信息）；**旧 `.flag-badge` 保留**，其"涉及此模块的 assessment findings 启发式"与 evidence module 的归属 finding 是不同语义（例：`ts/auth` evidence pass 0 finding，但旧 flag-badge 仍显示 1 个关联 finding）——两者都不是错误；绿 pass / advisory / unknown / not_run 只反映投影 status，**无 finding ≠ 行为已被测试**（title 与 Inspector 都写明），真实验证缺口见 gaps。
  - **离线 / 失败 / 过期**：离线演示（`file://`、state connection=demo）不请求 evidence、不渲染徽标或证据节，旧演示保持原样。API 模式 `/api/evidence` 失败（400/500/网络/JSON/schema 不符）→ 清空 `state.evidence`（旧徽标消失、不保留过期假状态）、warning toast（loadState / 手动刷新 / 重试路径）或静默失败（compile / rewrite 的 best-effort 刷新；Inspector 仍显示 `.ev-unavailable` 错误 + 重试）；旧 UI 全部照常可用；重试按钮重新 GET。**注入/覆盖测试只发生在测试页面内存（fetch 包装）**，不改后端；真实失败路径已由 500/格式错覆盖。加载中显示 `.ev-pending`；无自动轮询 / 焦点刷新 / 磁盘监听：evidence 是只读投影，`/api/state` / 外部 artifacts 改动后要等下一次 state 加载、手动刷新按钮、或 compile / rewrite 后的 best-effort 重读；旧 evidence 可能短暂过期（不显示 stale 标记——刷新失败会清空而不是标 stale）。`compile` 成功 hook 的真实新 GET 已在 E2E 观察；`rewrite` 成功 hook 为同类 best-effort 调用（未单独 E2E；in-place 则 reload state 会非静默重读）；在刷新请求进行中再次 reload state 由 `evidenceSeq` 丢弃旧响应（未 E2E 竞态）。服务端 400 的 `{error}` 文案原样显示在 `.ev-error`（转义文本，无 HTML 注入）。
  - **链的交互 / 可访问性**：finding 行是原生 `<button>`，`aria-expanded` 随状态；`aria-controls` 始终指向存在的 `.ev-finding-body`（折叠时 body 有 `hidden`，不是移出 DOM）；`.ev-chev` 仅视觉旋转。键盘 Enter 已用真实 CDP 按键验证（聚焦 button → 展开 → 恢复焦点到同一按钮）；Space 为原生 button 语义但未单独断言；Tab 顺序随 DOM（Inspector 滚动区）；`.ev-refresh` / `.link-btn` 均有 title / aria-label 或文字。屏幕阅读器未实读；展开全部 / 收起按钮点击后焦点恢复依赖 `data-focus-key`（已为 toggle / link 设置）；切换模块时展开集沿用相同 finding id 的 key（不会自动滚动到证据节；Inspector 只在 selection 变化时回到顶部）。**展开状态仅保存在页面内存 `evidenceUi.expanded`（Set），不是 localStorage**：切模块 / 刷新 evidence 仍保留，整页 reload 或新窗口恢复默认全折叠。`全部展开` 只展开当前选中模块的 finding；`全部收起` 清空整个会话展开集。无动画性能问题；每次切换 re-render 整个 Inspector（含旧内容），长名单/多次展开可能稍慢（demo 2 findings；更大 bundle 未压测）。
  - **字段渲染**：`.ev-fields` 逐项显示事件实际拥有的键（fixed order：kind/status/summary/ruleId/severity/message/evidence/fingerprint/line/dimension/sourcePath/provenance/recorded/timestamp/… 然后按字母序显示任何额外键；值为 null/undefined 不显示；对象/数组用只读 JSON 文本）；`id` 在 `.ev-event-id` 显示，不在 dl 重复；事件摘要/长 message/evidence 不截断（会换行；`.ev-json` max-height 仅用于 before/after/review/comparison）。未做字段白名单裁剪（schema 新字段会按原样展示）；未做语法高亮、复制按钮或 evidence 搜索/导出。`event.kind` 当前 demo 只有 static_finding（gate/command/attempt/sarif 等事件不会出现在 finding 展开中；若 finding 引用 command_check 会按实际事件展示，但该形态未 E2E）。**每条 finding 多 evidence 事件、command/sarif 事件、空 evidenceIds、找不到的 evidenceIds 的 UI 分支**只有部分由逻辑覆盖（demo 每条 finding 恰好 1 个 static event；缺节点测试覆盖模块级，不是 evidenceId 级）——未逐一 E2E。`.ev-fields` 值仅作转义文本写入（无 HTML 注入）。
  - **gaps 语义**：每个选中模块的 Inspector 都会列出 bundle 的**全部** gaps（不隐藏）；关系标签：无 `nodeId` = 全局；`nodeId` 是当前 module 节点 id 或它的 child finding id = 相关；其它（含 synthetic / attempt / 别的模块）= 其它（半透明）。所以全局 gap（如 demo `verification_incomplete`）会出现在每个模块上（这是设计：验证缺口是全局事实）；related 计数/hint 只统计相关者。`gaps[]` 为空只表示投影未列缺口（不保证上游验证充分）；未把 unknowns 当 gaps。gap 顺序按 bundle 原样。
  - **未改语义**：不修改 `/api/state`、`/api/evidence`、assessment、verdict、findings 或任何旧 API；只新增只读展示与状态。旧 assessment findings、结构操作、菜单、保存 / 冲突 / 历史、查找替换逻辑未改（回归见 §6）。B3（真实 before/after 采集与 diff、人审 UI、run/attempt 切换）未开始。测试仅 Chromium headless 1280×800 + release 00:01:15；未测 Firefox/Safari、窄屏/高缩放、屏幕阅读器；未压测大 bundle。
- **字体依赖本机**：没有打包 Inter / JetBrains Mono；本机回退到 Segoe UI / Cascadia Mono / 微软雅黑。没有 webfont 请求。
- **展示范围**：`assessment.gates` / `dimensions` / `unknowns` 未在 UI 中展示；`project.map.json` / `report.md` / `passport.md` 等其它 `.autoatlas` 文件不在只读标签里（只有 quality.yaml 与 assessment.json）。Problems 表头只有三列（问题 / 位置 / 规则）；窄屏下位置列固定 168px 会截断长路径（tooltip 可看全文）。
- **可访问性**：键盘与焦点恢复基本覆盖，但未做屏幕阅读器实测 / 高对比主题 / 完整 ARIA 审计；卡片是 `role="group"` 可聚焦但非原生 button（Enter/Space/←/→ 已处理）。
- **浏览器**：只在 Chromium Edge（2026 当前版，headless）实测；其它浏览器未验证。
- **安全 / 数据**：所有来自 state / plan / prompt / 文件内容的字符串在写入 HTML 前都经 `escapeHtml`（文件内容只写入 `textarea.value`，不拼 HTML）；结构操作与编辑草稿只在前端内存；除用户显式 `Ctrl+S` / 「保存」触发 `POST /api/file` 真实写盘、以及真实编译由 Rust 后端写入 `.autoatlas/` 外，UI 不做本地持久化。`/api/file` 的路径沙箱 / 大小 / UTF-8 校验由后端（task-9）负责；前端不做路径合法性判断（只把 tree / projectMap 里拿到的路径发回后端）。
