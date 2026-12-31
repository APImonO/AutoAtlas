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
