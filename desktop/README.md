# AutoAtlas Studio — Desktop shell (Tauri v2)

AutoAtlas Studio 的原生桌面壳。`desktop/` 是一个**独立的 Rust crate**，复用主 crate 的
`autoatlas::studio::serve(root, port)` 本地 HTTP server，并用 Tauri v2 打开一个无边框窗口加载它。
本目录之外的文件（主 crate `Cargo.toml` / `src/**` / `studio/**` / `docs/**` / `README.md`）均未改动。

![AutoAtlas Studio 桌面窗口（2422×1513 的 OS 截屏，150% DPI，无系统标题栏）](screenshots/desktop-window.png)

## 工作方式

1. 解析项目根目录：第一个 CLI 参数 → 环境变量 `AUTOATLAS_PROJECT_ROOT` → 默认 `../examples/polyglot-demo`（相对 `desktop/` crate）。
2. 从 `127.0.0.1:4317` 起探测空闲端口（连续 64 个；都占用则让系统分配），在一个后台线程里调用
   `autoatlas::studio::serve(&root, port)`。
3. 轮询 `GET /api/health`，确认返回 `200 {"ok":true}` 后才创建窗口。
4. 用 Rust 侧 `WebviewWindowBuilder` 创建窗口：label `main`、标题 `AutoAtlas Studio`、
   `inner_size(1600, 1000)`、`min_inner_size(1280, 760)`、`decorations(false)`、`resizable(true)`、居中；
   加载 `http://127.0.0.1:<port>/`（`WebviewUrl::External`）。
5. 关闭最后一个窗口 → Tauri 事件循环结束 → 进程退出，后台 HTTP 线程随进程结束（没有独立的 stop 接口）。

窗口用 `inner_size` 设定，因此 100% 缩放时外框约 1600×1000，150% 缩放时为 2400×1500 物理像素。
无边框窗口由 tao 的 undecorated-with-shadow 实现，仍保留系统缩放/投影与任务栏图标。

## 前置条件

- Windows 10/11 x64，已安装 Microsoft Edge WebView2 Runtime（本机实测 159.x）。
- Rust + Cargo。本机：`rustc 1.101.0` / `cargo 1.101.0`，工具链 `stable-x86_64-pc-windows-gnu`。
- MinGW-w64 UCRT 工具链（`gcc` / `windres` / `ar` / `ld`）和 `cargo` 在 `PATH` 中。
- 首次构建需要访问 crates.io（409 个锁定依赖；`tauri 2.13.1`、`tauri-build 2.8.1`、`wry 0.58.3`、`tao 0.38.1`，见 `Cargo.lock`）。

本机 PowerShell 的 `PATH` 前缀：

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;C:\Users\ASUS\AppData\Local\Microsoft\WinGet\Packages\BrechtSanders.WinLibs.MCF.UCRT_Microsoft.Winget.Source_8wekyb3d8bbwe\mingw64\bin;$env:Path"
```

MinGW 装在别处时，把第二段换成自己的 `...\mingw64\bin` 即可。

## 构建与启动

在仓库根目录（`D:\Project\repository\AutoAtlas`）执行：

```powershell
# 构建（独立产物：desktop/target/ 与 desktop/Cargo.lock）
cargo build --manifest-path desktop/Cargo.toml

# 启动，使用默认项目根：<repo>/examples/polyglot-demo
cargo run --manifest-path desktop/Cargo.toml

# 指定项目根（CLI 第一个参数）
cargo run --manifest-path desktop/Cargo.toml -- D:\path\to\your\project

# 或通过环境变量指定
$env:AUTOATLAS_PROJECT_ROOT = "D:\path\to\your\project"
cargo run --manifest-path desktop/Cargo.toml

# 查看参数说明
cargo run --manifest-path desktop/Cargo.toml -- --help
```

- 相对路径：CLI 参数 / 环境变量按**调用者当前目录**解析；内置默认值按 `desktop/` crate 位置解析，与 cwd 无关。
- 仅第一个 CLI 参数被当作项目根；`--help` / `-h` 打印用法（不会当作根目录）。
- 根目录必须存在且是目录；否则打印错误并以非零码退出（release 构建还会弹原生错误对话框）。
- 可执行文件：`desktop/target/debug/autoatlas-desktop.exe`；release 为
  `desktop/target/release/autoatlas-desktop.exe`（`windows_subsystem = "windows"`，无控制台窗口）。
- 若项目根下没有 `studio/`，现有 `autoatlas::studio` 会回退到其编译时记录的仓库 `studio/` 目录；
  也可用既有的 `AUTOATLAS_STUDIO_DIR` 环境变量覆盖 Studio 资源目录（主 crate 的行为）。

启动日志示例（实际运行）：

```text
Atlas Studio — http://127.0.0.1:4317/
  repo: \\?\D:\Project\repository\AutoAtlas\examples\polyglot-demo
  assets: D:\Project\repository\AutoAtlas\studio
  press Ctrl+C to stop
AutoAtlas Studio desktop
  project root: D:\Project\repository\AutoAtlas\examples\polyglot-demo
  studio URL:   http://127.0.0.1:4317/
[desktop] window ready: label="main" title="AutoAtlas Studio" 1600x1000
```

`[desktop] window ready` 出现后再过几十毫秒 WebView2 才完成页面加载（窗口先出现，页面随后渲染）。

## 桌面窗口与前端 Tauri API

`studio/` 页面已由前端负责人接入 Tauri 全局 API（本 crate 不修改 `studio/`）：检测到
`window.__TAURI__.window.getCurrentWindow()` 时给 `<html>` 加 `is-desktop`，显示标题栏右侧的
最小化 / 最大化 / 关闭按钮；按住标题栏空白拖动、双击空白切换最大化。调用的 Tauri API：

```js
const appWindow = window.__TAURI__.window.getCurrentWindow();
await appWindow.startDragging();   // 按下标题栏空白处
await appWindow.minimize();
await appWindow.toggleMaximize();
await appWindow.isMaximized();    // 用于切换最大化/还原图标
await appWindow.maximize();
await appWindow.unmaximize();
await appWindow.close();
```

`window.__TAURI__` 由 `app.withGlobalTauri: true` 注入；上述命令的权限由 capability 授予（见下）。

## Tauri v2 配置要点

- `desktop/tauri.conf.json`
  - `app.withGlobalTauri: true`：注入 `window.__TAURI__`。
  - `app.windows: []`：窗口不在静态配置里创建，而由 `src/main.rs` 按动态端口创建，label 固定 `main`（capability 按此 label 匹配）。
  - `build.frontendDist: "../studio"`：为 Tauri 构建上下文提供现有的 Studio 资源目录；**窗口实际加载的是内嵌 HTTP server 的地址**，不是 `tauri://localhost` 资源，因此前端仍与 `/api/*` 同源。
  - `bundle.active: false`：本阶段只产出一个可执行文件，不生成安装包；`icons` 列表仍用于 exe 图标/窗口默认图标。
  - `app.security.csp: null`：不额外注入 CSP，沿用本地 Studio 页面现有资源。
- `desktop/capabilities/default.json`
  - `windows: ["main"]`，`remote.urls: ["http://127.0.0.1:*"]`。
    Tauri 2.13 用 `UrlPattern`（WHATWG URLPattern 语义）解析 `remote.urls`，并在路径为空时规范为 `*`，
    因此该模式匹配任意端口、任意路径的 `http://127.0.0.1` 页面。实测远程的 `http://127.0.0.1:4317/`
    页面成功调用了下列除 `startDragging` 外的全部命令（`startDragging` 需真实鼠标拖动，见实测记录）。
  - 权限：
    - `core:default`
    - `core:window:allow-start-dragging`
    - `core:window:allow-minimize`
    - `core:window:allow-close`
    - `core:window:allow-toggle-maximize`
    - `core:window:allow-maximize`
    - `core:window:allow-unmaximize`
    - `core:window:allow-is-maximized`
  - 只授了窗口控制与 `core:default`，没有 fs/shell/http 等插件；`set-size`、`unminimize` 等未授予页面（`unminimize` 仅在本壳启动时由 Rust 侧调用）。
- `desktop/gen/schemas/*`：`tauri-build` 生成的 ACL / 编辑器 schema 缓存（配合 capability 的 `$schema`，可保留）。

### 安全边界

- HTTP server 仅绑定 `127.0.0.1`，复用现有 Studio 的无鉴权本地服务；不对外网开放。
- 窗口只加载本壳选出的 `http://127.0.0.1:<port>/`，不提供地址栏或任意导航入口。
- `remote.urls` 按需求覆盖 `http://127.0.0.1:*`（所有回环端口）：如果本机另有监听回环端口的网页被加载进这个窗口，它也能使用这些窗口控制权限。若要收紧，可固定端口并同步收窄 `remote.urls` 与端口探测策略。

## 文件清单

| 路径 | 说明 |
| --- | --- |
| `desktop/Cargo.toml` | 独立 crate：`autoatlas = { path = ".." }`、`tauri 2`（`image-png`）、`tauri-build 2`、`serde`、`serde_json` |
| `desktop/Cargo.lock` | 锁定依赖（tauri 2.13.1 / tauri-build 2.8.1 等） |
| `desktop/build.rs` | `tauri_build::build()` |
| `desktop/tauri.conf.json` | Tauri 应用配置（见上） |
| `desktop/capabilities/default.json` | 远程回环页面 ACL + 窗口权限 |
| `desktop/src/main.rs` | 根目录解析、端口探测、后台 studio server、健康检查、窗口创建/显示、错误处理 |
| `desktop/icons/*` | 自绘 AutoAtlas 图标（`32x32.png`、`128x128.png`、`128x128@2x.png`、`icon-512.png`、多尺寸 `icon.ico`），原创、无第三方素材 |
| `desktop/gen/schemas/*` | 构建生成的 ACL/schema（见上） |
| `desktop/screenshots/desktop-window.png` | 运行时 OS 级窗口截图（不含任何私有信息；界面内容为当前 Studio 的真实渲染） |
| `desktop/target/` | Cargo 构建产物（被根 `.gitignore` 的 `target/` 忽略，未删除以便复核/快速重跑） |

`src/main.rs` 结构：`resolve_root`（三步优先级 + `canonicalize` 校验）→ `pick_free_port`（4317..=4380 探测，退化到 `:0`）→
`start_studio_server`（后台线程 + `mpsc` 提前退出检测）→ `studio_health_ok`（真实 HTTP `GET /api/health`）→
`tauri::Builder::setup`（创建窗口、设默认图标、`show/unminimize/set_focus`）→ `app.run` 阻塞至窗口关闭。

## 实测记录（2026-12-31，本机 150% DPI，2560×1600 屏幕）

构建与启动：

- `cargo build --manifest-path desktop/Cargo.toml` → **exit 0**。首次 8m53s（含 409 个依赖解析/下载/编译）；改动后增量 17.79s。
- 唯一构建告警（首次与增量均出现，GNU toolchain）：
  `linker stderr: ... ld.exe: .rsrc merge failure: multiple non-default manifests` →
  Rust `linker_messages` warning；exe 正常生成、图标/DPI/窗口均正常，属 MinGW `ld` 合并默认 manifest 资源时的良性告警，未阻断。
- 启动后的进程（PowerShell `Get-Process autoatlas-desktop`）：`MainWindowTitle = AutoAtlas Studio`、非零 `MainWindowHandle`、`Responding = True`。
- 内嵌 server：`127.0.0.1:4317` 监听（日志 URL `http://127.0.0.1:4317/`；PID 为桌面进程）。
  WebView2 调试目标：`title = "polyglot-demo · AutoAtlas Studio"`、`url = http://127.0.0.1:4317/`，页面 `readyState = "complete"`。

窗口与权限（WebView2 远程调试 `Runtime.evaluate` + Win32 读取，150% DPI）：

| 检查 | 结果 |
| --- | --- |
| `window.__TAURI__` 注入 | `hasGlobalTauri = true`；`getCurrentWindow()` 可用，`label = "main"` |
| Studio 桌面模式 | `html.is-desktop = true`；`win-min / win-max / win-close` 均显示（`display:flex`，46×28 CSS px）；`data-tauri-drag-region` 已由前端移除（改用 JS `startDragging`） |
| 窗口尺寸 | 客户区 `2400×1500` 物理 px @ dpi 144 = `1600×1000` 逻辑 px；JS `innerWidth/innerHeight = 1600×1000`、`devicePixelRatio = 1.5` |
| 无边框 | OS 截屏（见 `screenshots/desktop-window.png`）无 Windows 标题栏/边框按钮，顶部直接是 Studio 自绘标题栏；最小化后 Win32 `IsIconic = true`，恢复后 `false` |
| `isMaximized()` | 初始 `false` → `maximize()` 后 `true`（客户区 2560×1528 物理 px）→ `unmaximize()` 后 `false`（回到 2400×1500 客户区） |
| `toggleMaximize()` | 连续两次：`true` → `false` |
| `minimize()` | 返回成功；Win32 `IsIconic = true`（测试用 `ShowWindow(SW_RESTORE)` 恢复） |
| `close()` | Promise 触发 `target_closed`；后台任务以 **exit code 0** 结束；进程消失、4317 端口释放 |
| 最小尺寸 | 向窗口发送 `WM_GETMINMAXINFO`：`ptMinTrackSize = (1942, 1153)` 物理 px（= 1280×760 逻辑内尺寸 1920×1140 + undecorated 阴影偏移 22×13）。即 Windows 交互式缩放的最小约束正确。注：测试用 `SetWindowPos(900,600)` 可绕过 `WM_GETMINMAXINFO` 强改小（Win32 程序化行为），不代表用户拖拽；真实边缘拖拽留给 lead 手动复核 |
| 启动可见性 | 从隐藏后台控制台启动时曾出现初始 `IsIconic = true`；在 `setup` 中显式 `show() + unminimize() + set_focus()` 后重新构建，后台启动 `IsIconic = 0`、窗口可见 |

**未自动化验证（需 lead 真实鼠标复核）**：`startDragging()` 按下标题栏空白实际拖动窗口；从窗口边缘的交互式缩放至最小尺寸。
`core:window:allow-start-dragging` 已在同一 capability 中并通过构建期权限解析（不存在的 permission 会使 Tauri 构建失败），其余同批窗口命令均已通过远程页面实测。

## 已知限制与后续

- **未打包安装器**：`bundle.active = false`，未做 NSIS/MSI、代码签名、自动更新、单实例插件。需要安装包时再启用 `bundle.active` 并配置 Tauri CLI / 图标 / 签名；当前 GNU 工具链下仅验证了 debug 二进制；release 未实测。
- **端口竞态**：`pick_free_port` 探测后释放监听，再由 `serve` 重新 bind；极短窗口内若被别的进程抢占，`serve` 会返回错误、壳以明确错误退出（不会加载错误页面），重跑即可。彻底消除需改 `serve` 接收预绑定 listener（涉及主 crate，本任务不改）。
- **单实例**：未启用 single-instance；多开时各自选端口开窗、互不共享状态。
- **无边框窗口**：窗口操作依赖 Studio 页面与 Tauri 权限；若页面 JS 出错或资源加载失败，窗口没有系统标题栏兜底（仍可 Alt+F4）。测试中页面加载正常。
- **仅 Windows GNU 实测**：代码以 `cfg(windows)` 保护原生错误对话框/控制台子系统；Tauri 本身跨平台，但未在 MSVC 或其它系统验证。
- **构建告警**：GNU `ld` 的 `.rsrc merge failure: multiple non-default manifests` 告警保留（见上），不影响运行。
- **未修改主 crate / `studio/**` / docs / 根 README**：全部交付物都在 `desktop/**`。
