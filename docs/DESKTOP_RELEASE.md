# AutoAtlas Studio — Desktop release 记录（R4b，部分完成）

> 状态时间：2026-12-31 22:26（+08:00）。
> 按 lead 最新指示（以根 `plan.md` 为准，桌面分发/安装包/单实例后置到 Phase 2），R4b 在
> **release 二进制构建与运行验证完成之后**停止；安装包与单实例**未完成**，本文只记录实际证据，
> 不把未做的事写成已完成。R4b 的 task-25 未标记完成，留待计划调整后继续。

## 1. 已完成：release 二进制构建（实际 exit 0）

| 项 | 值 |
| --- | --- |
| 命令 | `cargo build --release --manifest-path desktop/Cargo.toml --locked` |
| 工具链 | `rustc 1.101.0` / `cargo 1.101.0`（`stable-x86_64-pc-windows-gnu`） |
| 结果 | **exit 0**，耗时 **239 s（3 分 58 秒）**，冷启动（首次生成 `desktop/target/release/`） |
| exe | `desktop/target/release/autoatlas-desktop.exe` |
| 大小 / 时间 | **33,378,279 字节（约 31.83 MiB）**，mtime **2026-12-31 22:23:27 +08:00** |
| SHA-256 | `101A3CCE3F4F07740DBA0EE257201E7DDEAF3F3EF6D0F36494324C2F88D8587D` |
| 告警 | 仅 1 条，与既有 debug 构建相同：GNU `ld.exe: .rsrc merge failure: multiple non-default manifests`（`linker_messages` warning，不阻断，exe 正常生成/运行） |
| 同目录附带 | `WebView2Loader.dll`（160,880 B，由构建产出；分发时需与 exe 同目录） |

冷构建日志（含完整命令回显与该告警）保留在 `desktop/target/r4b-logs/release-build.log`、
`release-build.meta.txt`（`target/` 被忽略，可随时删除，不影响源码）。

复现（PowerShell，在仓库根）：

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;C:\Users\ASUS\AppData\Local\Microsoft\WinGet\Packages\BrechtSanders.WinLibs.MCF.UCRT_Microsoft.Winget.Source_8wekyb3d8bbwe\mingw64\bin;$env:Path"
cargo build --release --manifest-path desktop/Cargo.toml
```

## 2. 已完成：release 实际运行验证（非只编译）

启动（默认项目根 `examples/polyglot-demo`，无参）：

```powershell
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9230'   # 仅验证用，可省略
Start-Process -FilePath 'desktop\target\release\autoatlas-desktop.exe' -WorkingDirectory (Get-Location)
```

实测结果（两次启动，第二次为最终验证）：

| 检查 | 结果 |
| --- | --- |
| 进程/窗口 | 第二次启动 PID 36076：`MainWindowTitle = AutoAtlas Studio`、`MainWindowHandle ≠ 0`、`Responding = True`、约 47 MB 工作集 |
| 内嵌 Studio server | `GET http://127.0.0.1:4317/api/health` → **200** `{"ok":true}`；4317 监听属主为 release 进程本身 |
| WebView2 页面（CDP `/json`） | target `title = polyglot-demo · AutoAtlas Studio`，`url = http://127.0.0.1:4317/`，`readyState = complete` |
| Tauri 注入/桌面模式 | `window.__TAURI__` 存在；`html.is-desktop = true`；`getCurrentWindow().label = "main"`；`win-controls/win-btn/win-close` 计算样式为 `flex` |
| 窗口几何 | JS `innerWidth × innerHeight = 1600 × 1000`，`devicePixelRatio = 1.5` |
| 窗口 API | `isMaximized()`：`false` → `toggleMaximize()` → `true` → 再 toggle → `false`（Promise 均成功） |
| 关闭 | 页面调用 `getCurrentWindow().close()` 后进程退出，**exit code 0**（Watcher 记录：22:24:47.724 启动，22:25:20.667 退出） |

遗留观察（如实记录，未定因）：**第一次**启动（PID 36624，22:23:39）在运行约 30 秒后进程消失，未产生
WER / Application 事件日志崩溃记录，原因未查明（不排除被外部清理）；**第二次**启动（PID 36076）稳定运行
约 33 秒直至我们主动 `close()` 并以 exit 0 退出。因此“长时间驻留稳定性”未完成专项验证。

## 3. 未完成：Windows 安装包（NSIS/MSI）

- **没有生成任何安装包**；未实际运行 `npx @tauri-apps/cli build` / NSIS / MSI / 签名 / 干净机安装。
- `desktop/tauri.conf.json` 的 `bundle.active` 仍是 `false`，未改 `bundle.targets`，未加 signing/updater 配置。
- 只做了预检：本机未安装 NSIS / WiX；npm registry 可达（CLI 可下载）；`github.com` 探测超时（Tauri bundler
  下载 NSIS/WiX 工具链通常走 GitHub，**是否能下载未验证**，仅记为风险，不作为“无法打包”的结论）。
- 曾用 `npx --yes @tauri-apps/cli@^2 --version` 做预取，被 lead 的停止指令打断，未产生可用 CLI 结果，
  也未修改任何 bundle 配置。
- 后续若要做：设 `bundle.active=true`、`bundle.targets=["nsis"]`（或 `["msi"]`），安装 Tauri CLI 后
  `npx @tauri-apps/cli@^2 build --manifest-path desktop/Cargo.toml`；注意签名（当前未签名，SmartScreen
  会警告）、干净机安装验证、自动更新（未配置）。GNU 工具链下的 MSI/NSIS 兼容性未验证。

## 4. 未完成：单实例

- **未启用、未构建、未做双开验证**。
- 尝试过程：评估了 `tauri-plugin-single-instance = "2"`（crates.io 索引显示最新 2.x 为 2.5.5，要求
  rustc ≥ 1.90，与本机 1.101 及 tauri 2.13.1 兼容）；在 `desktop/Cargo.toml` / `desktop/src/main.rs`
  加了依赖与“第二实例回调：`unminimize + show + set_focus` 既有 `main` 窗口（不切换项目根）”的改动后
  启动重编，**在 `Updating crates.io index` 阶段即被停止**（未编译、未改 `Cargo.lock`）。
- 收尾时已**完整回退这两处改动**：`desktop/Cargo.toml`、`desktop/src/main.rs` 与改动前一致（已核对无
  `single_instance` / `Manager` 残留），`desktop/Cargo.lock` mtime 仍为 19:43:44（未被本次尝试改动），
  `desktop/target/release/autoatlas-desktop.exe` 仍是上文 22:23:27 的已验二进制（哈希未变）。
- 因此当前行为：多开各自选端口、各自开窗，无单实例保护。后续按 Phase 2 计划再做。

## 5. 收尾状态 / 给 lead 的注意事项

- **没有留下由 R4b 启动的测试进程**：`autoatlas-desktop` 进程 0 个；我的 `cargo` / `rustc` / `npx` 子进程
  均已退出；4317–4380 与 9230 无监听（22:26 核对）。测试用的两个 WebView2 调试端口随进程退出释放。
- `desktop/target/debug/autoatlas-desktop.exe` 未被本任务改动（仍为 22:18:02 的 debug 构建，285,171,117 B）；
  本任务只写 `desktop/target/release/**`、`desktop/target/r4b-logs/**` 及本文件。**debug 实例当前未运行**，
  lead 可按原方式重启（`cargo run --manifest-path desktop/Cargo.toml` 或直接运行该 debug exe）。
- 源码净变化：**仅新增本文件**；`desktop/src/main.rs`、`desktop/Cargo.toml`、`desktop/tauri.conf.json`、
  `desktop/README.md` 等与 R4b 开始前一致（`desktop/README.md` 仍写着“release 未实测 / 未打包 / 未单实例”，
  这些是旧的限制描述；按“停止改 desktop/**”要求本次未改它，lead 可在更新根 README 时一并修订）。
- 验证辅助脚本与日志（`desktop/target/r4b-logs/cdp-eval.mjs`、`release-build*.log`、`run2.txt` 等）在
  git 忽略的 `desktop/target/` 下，仅作证据保留，可删。
- 限制：未签名；未在干净 Windows VM 安装验证；无自动更新；未打 zip/便携包；仅 Windows GNU x64 实机验证。
