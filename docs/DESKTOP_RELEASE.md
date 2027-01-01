# AutoAtlas Studio — Desktop 构建与运行

桌面壳（Tauri v2）的构建配置、目录结构与窗口 API 见 [`desktop/README.md`](../desktop/README.md)。
本文说明 release 构建与启动验证结果，以及尚未提供的分发能力。

## 1. Release 构建

| 项 | 值 |
| --- | --- |
| 命令 | `cargo build --release --manifest-path desktop/Cargo.toml --locked` |
| 工具链 | `rustc 1.101.0` / `cargo 1.101.0`（`stable-x86_64-pc-windows-gnu`） |
| 产物 | `desktop/target/release/autoatlas-desktop.exe` |
| 同目录附带 | `WebView2Loader.dll`（由构建产出；分发时需与 exe 同目录） |
| 告警 | 1 条 GNU `ld.exe: .rsrc merge failure: multiple non-default manifests`（`linker_messages` warning；不阻断，exe 正常生成/运行） |

构建日志位于 `desktop/target/` 下；该目录被根 `.gitignore` 忽略，可随时删除，不影响源码。

复现（PowerShell，在仓库根）：

```powershell
cargo build --release --manifest-path desktop/Cargo.toml
```

需要 `cargo` 与 MinGW-w64 UCRT 的 `gcc` / `windres` / `ar` / `ld` 在 `PATH` 中（见桌面壳 README 的前置条件）。

## 2. Release 运行验证

启动（默认项目根 `examples/polyglot-demo`，无参）：

```powershell
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9230'   # 仅验证用，可省略
Start-Process -FilePath 'desktop\target\release\autoatlas-desktop.exe' -WorkingDirectory (Get-Location)
```

在 Windows x64 + WebView2 环境下验证过的行为：

| 检查 | 结果 |
| --- | --- |
| 进程 / 窗口 | `MainWindowTitle = AutoAtlas Studio`、`MainWindowHandle ≠ 0`、`Responding = True` |
| 内嵌 Studio server | `GET http://127.0.0.1:4317/api/health` → **200** `{"ok":true}`；4317 监听属主为 release 进程本身 |
| WebView2 页面（CDP `/json`） | target `title = polyglot-demo · AutoAtlas Studio`，`url = http://127.0.0.1:4317/`，`readyState = complete` |
| Tauri 注入 / 桌面模式 | `window.__TAURI__` 存在；`html.is-desktop = true`；`getCurrentWindow().label = "main"`；`win-controls/win-btn/win-close` 计算样式为 `flex` |
| 窗口几何 | JS `innerWidth × innerHeight = 1600 × 1000`，`devicePixelRatio = 1.5` |
| 窗口 API | `isMaximized()`：`false` → `toggleMaximize()` → `true` → 再 toggle → `false`（Promise 均成功） |
| 关闭 | 页面调用 `getCurrentWindow().close()` 后进程退出，**exit code 0** |

**未验证**：长时间驻留稳定性（验证窗口内进程稳定运行约 33 秒后主动关闭）；Windows 安装包、单实例与干净机安装见下文。

## 3. 尚未提供：Windows 安装包（NSIS / MSI）

- 当前**不生成安装包**：未运行 `npx @tauri-apps/cli build` / NSIS / MSI / 代码签名 / 干净机安装。
- `desktop/tauri.conf.json` 的 `bundle.active` 为 `false`，未设置 `bundle.targets`，无 signing / updater 配置。
- 预检观察：开发机未安装 NSIS / WiX；npm registry 可达；`github.com` 探测超时（Tauri bundler 下载 NSIS/WiX 工具链通常走 GitHub，**是否能下载未验证**）。
- 后续若要做：设 `bundle.active=true`、`bundle.targets=["nsis"]`（或 `["msi"]`），安装 Tauri CLI 后
  `npx @tauri-apps/cli@^2 build --manifest-path desktop/Cargo.toml`；同时考虑签名（当前未签名，SmartScreen
  会警告）、干净机安装验证、自动更新（未配置）。GNU 工具链下的 MSI/NSIS 兼容性未验证。

## 4. 尚未提供：单实例

- 当前**未启用** single-instance；多开时各自选端口、各自开窗，互不共享状态，无单实例保护。
- 若要实现：`tauri-plugin-single-instance = "2"`（crates.io 上 2.x 的 2.5.5 要求 rustc ≥ 1.90，与当前工具链兼容）加依赖，在 `desktop/Cargo.toml` / `desktop/src/main.rs` 注册插件，并在第二实例回调里 `unminimize + show + set_focus` 既有 `main` 窗口（不切换项目根）；需要重新构建并验证双开行为。

## 5. 分发注意与已知限制

- **未签名**：SmartScreen 可能警告；未在干净 Windows VM 做安装/运行验证。
- **无自动更新**：没有 updater 配置；分发新版本需手工替换。
- **无 zip / 便携包**：只验证了 `desktop/target/release/` 下的可执行文件；如自行打包，`WebView2Loader.dll` 需与 `autoatlas-desktop.exe` 同目录。
- **仅 Windows GNU x64 实机验证**：WebView2 runtime 必需；MSVC 工具链与其它系统未验证。
- 构建产物位于 git 忽略的 `desktop/target/`；源码不依赖这些产物。
