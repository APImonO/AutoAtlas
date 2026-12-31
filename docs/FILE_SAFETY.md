# Studio 文件保存可靠性（R3 / S3-04）

本文说明 Studio 手动编辑的保存冲突检测、写前备份与恢复。

## 1. API 变化（向后兼容）

### `GET /api/file?path=<rel>`

返回 `{path, content, bytes, hash}`，`hash` 是当前磁盘字节的 SHA-256（64 位小写 hex）。旧的调用方忽略新增字段即可。

### `POST /api/file` — body `{path, content, baseHash?}`

- `baseHash` 是客户端上一次读取/保存得到的 `hash`。**传了且与当前磁盘 hash 不同** → HTTP **409**，不写任何文件：

```json
{
  "error": "file changed on disk since it was last loaded: src/app.js — reload or overwrite",
  "code": "conflict",
  "path": "src/app.js",
  "currentHash": "<64 hex>",
  "currentContent": "<磁盘当前完整文本>",
  "bytes": 123
}
```

- 不传 `baseHash` 仍可覆盖（兼容旧脚本），但 Studio UI 总是会传。
- 成功 → `{ok:true, path, bytes, hash, backup, unchanged}`：
  - `hash`：新内容的 SHA-256；下次保存用它作 `baseHash`。
  - `backup`：被覆盖前版本的相对路径（`.autoatlas/backups/files/<rel>/<timestamp>.bak`）；内容相同（`unchanged:true`）时不备份、`backup:null`。
  - 先写备份，再原子写新内容（同目录临时文件 + rename）。
  - 如果写新内容失败，磁盘文件保持原内容；备份可能已生成（无害）。

### `GET /api/file/history?path=<rel>`

返回 `{path, backups:[{name, bytes, file}]}`，按 **newest first**；`file` 是相对 repo root 的备份路径（可读/可另存）。仅当源文件当前存在时可用（沿用路径沙盒）。没有备份 → 空数组。

### `POST /api/file/restore` — body `{path, backup:"<name>"}`

- `backup` 必须是 history 返回的**纯文件名**（不允许 `/`、`\`、`..` 等）。
- 读取该 `.bak` 的 UTF-8 内容 → 以当前磁盘 hash 作为乐观锁再次校验 → 写前备份**当前**版本 → 写入旧内容。
- 返回与保存相同字段 + `restoredFrom`；因此恢复本身也可被恢复（当前版本已进 history）。
- 若 backup 不存在 / 非法 / 非 UTF-8 / 当前文件在读取期间变化 → 错误，不写坏文件。

## 2. 备份布局与保留

```
.autoatlas/backups/files/<原相对路径>/<YYYYMMDD-HHMMSS>-<9位纳秒>-<NN>.bak
```

- 例：`src/app.js` → `.autoatlas/backups/files/src/app.js/20261231-221530-123456789-00.bak`。
- 文件名等宽零填充 → 字典序即时间序。
- 每个文件仅保留最新 **20** 个版本（`.bak`），更旧的自动删除；没有全局备份配额（每个被编辑文件各自 20）。
- `.autoatlas/` 已被 analyze 排除，备份不会进入项目地图或评审 findings。
- 备份**仅**在通过 Studio `POST /api/file` / `/api/file/restore` 覆盖前生成；外部编辑器的修改/删除不会被追踪；`git` 历史仍是更权威的版本记录。
- 不备份旧内容的原始 mtime；文件名记录写入时的本地时间（未持久化时区信息）。
- 备份文件可能包含 secrets 等敏感内容：`.autoatlas/` 应保持不提交（根 `.gitignore` 已处理）；不要把备份目录当成加密存储。

## 3. 并发/竞态语义

- `baseHash` 检查与 rename 之间仍存在极短窗口（TOCTOU）：若另一个写入者恰在检查后、atomic rename 前修改文件，本次保存会覆盖它。Studio 是单用户本地工具；多写者需要外部锁或 git。
- 409 后 UI 可以用返回的 `currentHash` 重试覆盖；若期间又发生变化，会再次 409（不会静默放行）。
- `unchanged:true` 时不写盘、不产生备份、hash 不变。
- 路径沙盒沿用：仅 repo root 内已存在 UTF-8 文本，≤2 MiB，拒绝 `..`/绝对路径/`.git`/`node_modules`。

## 4. Studio UI 行为（task-23，studio-ui）

- 打开文件保存 `savedHash`；所有保存带 `baseHash`；成功用响应 `hash` 更新。
- 409 → 可拖动冲突对话框：**取消**（保留本地内容与 dirty）/ **重新载入磁盘版本**（编辑区换成 `currentContent`，hash 更新，清 dirty）/ **用我的内容覆盖**（用 `currentHash` 作为 baseHash 重发；仍冲突继续提示）。
- 编辑器 tool bar「历史版本」（若实现）：列出 backups；确认后 restore → 重新 GET 文档 → 编辑区显示旧版、savedHash/保存内容同步、dirty 清。
- 原位 `atlas rewrite --in-place` 若改动已打开文件，不会自动刷新编辑器；重新载入时如遇 hash 变化同样由后续保存触发 409（而不是静默覆盖）。

## 5. 限制

- 无自动保存草稿/崩溃恢复（计划 S3-04 剩余）；无跨窗口同步/文件 watcher；冲突检测是字节 hash，不提供可视化 diff（但仍可人工对比 currentContent 与编辑区）。
- 备份只保存覆盖前的最多 20 版；不包含未保存内容；不处理删除文件的备份保留（文件删后 history 需先恢复文件）。
- 不区分编辑器中的 CRLF/LF 规范化（与现有 textarea 行为一致：保存时按 textarea 内容写回；若原文件 CRLF 且浏览器 normalizes 换行为 LF，hash 会在第一次保存后改变——这是现有编辑器的限制，后续可处理）。
- 无认证/远程访问；Host/Origin/JSON/4MB 守卫仍适用。
- 还原不会回滚其他文件，也不替代 `git`。

## 6. 测试

- `tests/file_safety.rs`（7）：GET hash；匹配 baseHash 保存 + 备份旧字节；stale baseHash → Conflict（磁盘状态完整、不写、不备份）→ 用 currentHash 重试成功；相同内容 no-op；legacy unchecked write；history newest-first + restore 可逆；history/restore 路径遍历与未知备份拒绝；备份保留 ≤20 且最新备份内容正确。
- UI E2E 由 studio-ui 在 task-23 完成（冲突三分支、覆盖重试、历史恢复）。
