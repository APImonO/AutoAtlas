# 安装 AutoAtlas（Windows x64 preview）

> 适用版本：**v0.3.0-preview**（281 tests；2027-01-01 最终轮）。**推荐轻量安装 `-Lite`**：约 3.5 MB，CLI + 内置浏览器 Studio，无需桌面壳/WebView2。
> `atlas studio . --open`（自动打开默认浏览器）已随 `f05b15c` 刷新的 CLI 构建提供并在 Windows 实测；旧快照用 `atlas studio .` 并手动打开打印的 URL（见 §2）。
> 相关：[README](../README.md) · [USAGE.md](USAGE.md)（3 分钟上手） · [RESULTS_SUMMARY.md](RESULTS_SUMMARY.md) · [结构图](assets/autoatlas-architecture.svg) · [AutoAtlas-releases](https://github.com/APImonO/AutoAtlas-releases)

## 1. 支持范围与前置条件

| 项 | 说明 |
|---|---|
| 平台 | Windows 10/11 **x64**（preview；其它平台/架构暂无预编译包） |
| PowerShell | Windows PowerShell **5.1** 或 PowerShell **7**；脚本只用内置 cmdlet，无第三方模块 |
| 权限 | 普通用户即可，**不需要管理员**（默认装到 `%LOCALAPPDATA%\AutoAtlas`） |
| 网络（一键安装） | 能访问 GitHub（`github.com` / release 附件下载）；离线安装用 `-FromDirectory`，见 §7 |
| 外部工具 | 安装脚本**不依赖** `gh` / `git` / `curl.exe`，只用 `Invoke-WebRequest` / `Get-FileHash` / `Expand-Archive` 等内置能力 |
| 安装模式 | **Lite（推荐，`-Lite`）**：只下 CLI zip 约 3.5 MB（含浏览器 Studio 的 `ui\`）；**Full（默认，不带 `-Lite`）**：CLI + Studio 桌面壳，约 19.4 MB |
| Studio | Lite：现代浏览器 + `atlas studio . --open`，**不需要 WebView2**；Full 的桌面壳需要 Microsoft Edge **WebView2 Runtime**（Windows 11 通常已自带，Windows 10 可从 Microsoft 安装） |
| 状态 | **preview、未代码签名**；**自动更新默认关闭**（可选 `-AutoUpdate` 登记每日任务，见 §2.6）；没有 MSI/NSIS 安装包 |

> 安装脚本只做「同一 release 的 `SHA256SUMS.txt` 校验通过后才解压」。SHA-256 校验和不是代码签名，也不构成安全审计。

## 2. 推荐：轻量安装 `-Lite`（约 3.5 MB，浏览器 Studio；无需 WebView2）

把脚本下载成文件再运行——**不要把远端脚本直接管道给 `iex`**：

```powershell
Invoke-WebRequest -Uri "https://raw.githubusercontent.com/APImonO/AutoAtlas/main/scripts/install.ps1" -OutFile "$env:TEMP\install-autoatlas.ps1"
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite
```

`-Lite` 做什么：

1. 从 GitHub Release `v0.3.0-preview` **只下载** `SHA256SUMS.txt` 与 **CLI zip**（当前 `AutoAtlas-CLI-v0.3.0-windows-x64.zip`，3,502,342 B ≈ 3.50 MB；内含 `atlas.exe`、LICENSE、README 与 `ui\` 网页资源 5 个文件：index.html / style.css / app.js / demo-state.js / i18n.js）。
2. 按 `SHA256SUMS.txt` 校验 CLI zip 的 SHA-256；通过才解压。**不选择 / 不下载 / 不解压 Studio zip**（即使同一 release 或 `-FromDirectory` 目录里存在它），也不会要求它的校验和条目。
3. 解压到 staging → 换入 `%LOCALAPPDATA%\AutoAtlas\bin\` → 运行 `atlas.exe --version` 验证含 `0.3.0`；失败自动回滚。
4. 把 `...\bin` 追加到**用户 PATH**（已有则不重复；不改系统 PATH；`-NoPath` 则完全不动）。
5. 写 `install.json`：`installMode: "lite"`，`components` 只有 `cli`（含 `ui/...` 文件列表），**没有** `studio` 组件 / `studio\` 目录 / desktop exe / WebView2Loader.dll。
6. 若 `-InstallDir` 之前是完整安装：新 CLI 验证通过后移除旧 `studio\`，使目录收敛为 Lite 布局（旧桌面程序占用文件时给 warning，关闭后手删即可）。

安装完成后开一个**新终端**（让 User PATH 生效）：

```powershell
atlas --version        # atlas 0.3.0
atlas audit .          # 在你要检查的仓库里运行；退出码 0 通过 / 1 阻断 / 2 错误
atlas studio . --open  # 启动浏览器 Studio 并打开默认浏览器 http://127.0.0.1:4317/
```

- **`--open`**：Windows 用系统默认浏览器打开（内部 `cmd /C start "" <url>`）；自动打开失败会打印 `warning: could not open the default browser ...; open <url> manually`，手动打开终端打印的 URL 即可。**`--open` 已随 `f05b15c` 刷新的 CLI 构建提供**（本机实测 `atlas studio --help` 列出它，`atlas studio . --open --port 4397` 起服并拉起默认浏览器）；若你的旧快照不含它（报 `unexpected argument '--open'`），用 `atlas studio .` 并手动打开打印的 URL。macOS 走 `open`、Linux 走 `xdg-open`（代码已按平台实现，本 preview 未实测）。
- `--port` 可换端口：`atlas studio . --open --port 4320`；不带 `--open` 时只启动服务并打印 `Atlas Studio — http://127.0.0.1:<port>/`。
- 轻量安装的 `atlas studio .` 使用 `bin\ui\` 自带网页资源；**不需要源码仓库，也不需要桌面壳 / WebView2**。
- `-Lite` 与 `-SkipStudio` 同时给是允许的（结果相同：只装 CLI）；`-Lite` 与 `-SkipCli` 同时给 → 用法错误 exit 2。
- PowerShell 7 把 `powershell` 换成 `pwsh` 即可。建议先 `Get-Content "$env:TEMP\install-autoatlas.ps1"` 读一遍再运行；脚本就是仓库里的 [scripts/install.ps1](../scripts/install.ps1)。
- raw URL 已随 `main` 生效：实测下载所得脚本与仓库 `scripts/install.ps1` 字节一致；若 `Invoke-WebRequest` 因网络临时失败可重试，或按 §6 手动 zip / 克隆仓库后直接跑 `scripts\install.ps1`。

### 2.1 Lite vs Full 对比

| | **Lite（推荐，`-Lite`）** | **Full（默认，不带 `-Lite`）** |
|---|---|---|
| 下载量 | 约 **3.5 MB**：仅 CLI zip（当前 3,502,342 B） | 约 **19.4 MB**：CLI zip 3.50 MB + Studio zip 15.9 MB（当前 15,940,115 B） |
| 安装内容 | `bin\atlas.exe`、`bin\ui\`、LICENSE/README、`install.json`（`installMode:"lite"`） | 上述 CLI + `studio\autoatlas-desktop.exe`、`WebView2Loader.dll`、`studio\ui\`（`installMode:"full"`） |
| Studio | **浏览器版**：`atlas studio . --open`（现代浏览器；可 `--port` 换端口；同 C 面板 / 人审 / 证据链 / 自动草稿区） | 浏览器版 **或** **原生桌面窗口**（`autoatlas-desktop.exe <项目>`；离线、无地址栏） |
| 额外依赖 | 无（不需要 WebView2 / 桌面壳） | Microsoft Edge WebView2 Runtime |
| 适合 | 只想 `audit` / `evidence` / `badge` / 浏览器 Studio 的多数用户 | 想要独立桌面窗口的完整安装 |

> Lite 已包含浏览器 Studio 的全部功能（内置 `ui\` 与 CLI 的 `--open`）；Full 多出来的是**可选桌面壳**与 `studio\` 组件。

### 2.2 完整安装（默认 Full，不带 `-Lite`）

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1"
```

- 下载 `SHA256SUMS.txt` + **两个 zip**：`AutoAtlas-CLI-v0.3.0-windows-x64.zip` 与 `AutoAtlas-Studio-v0.3.0-windows-x64.zip`（约 19.4 MB）；两者都必须各有一条校验和且全部通过后才解压。
- 解压到 staging → 整体换入 `bin\` 与 `studio\` → 验证 `atlas.exe --version`（失败回滚）→ 加 User PATH → 写 `install.json`（`installMode: "full"`，`components.cli` + `components.studio`）。
- 完成后：

  ```powershell
  atlas --version
  atlas audit .
  atlas studio .          # 浏览器版：打开 http://127.0.0.1:4317/
  # 或桌面壳（需要 WebView2 Runtime；传项目路径）：
  & "$env:LOCALAPPDATA\AutoAtlas\studio\autoatlas-desktop.exe" D:\path\to\your\project
  ```

- 已经装 Lite 后想加桌面壳：重跑不带 `-Lite` 的命令即可（会补下 Studio zip 并恢复 `studio\` / `installMode:"full"`）。

### 2.3 参数

| 参数 | 默认 | 说明 |
|---|---|---|
| `-Lite` | 关 | **轻量安装（推荐）**：只下载/安装 CLI zip（`atlas.exe` + 内置 `ui\`）；不下载/不解压/不创建 Studio 桌面组件，无需 WebView2；`installMode:"lite"`；已有完整安装的旧 `studio\` 在新 CLI 验证通过后移除。不能与 `-SkipCli` 同用（exit 2）。 |
| `-Tag <tag>` | `v0.3.0-preview` | 要安装的 GitHub Release tag。资产名固定为 `AutoAtlas-CLI-v0.3.0-windows-x64.zip` / `AutoAtlas-Studio-v0.3.0-windows-x64.zip`（文件名里的版本号与 tag 不必相同）。只允许 `[A-Za-z0-9._-]`。 |
| `-InstallDir <dir>` | `%LOCALAPPDATA%\AutoAtlas` | 安装根目录。只替换其下的 `bin\`（以及 full 的 `studio\`），不动目录里的其它文件。 |
| `-NoPath` | 关 | **完全不读不写** User PATH；打印的命令改用完整路径。 |
| `-FromDirectory <dir>` | 无 | 离线/本地安装：从该目录读 zip 与 `SHA256SUMS.txt`，**不联网**；仍强制 SHA-256。`-Lite` 时只需要 CLI zip 与 CLI 校验条目。 |
| `-SkipStudio` | 关 | 只装 CLI（不创建 / 不改动 `studio\`）。等价于在 Studio 组件上跳过；但不会像 `-Lite` 那样移除已有的旧 `studio\`，`installMode` 仍记 `full`。 |
| `-SkipCli` | 关 | 只装 Studio（不创建 / 不改动 `bin\`，不改 PATH，不跑 `--version` 检查）。不能与 `-Lite` 或 `-SkipStudio` 同用。 |
| `-AutoUpdate` | 关 | **显式启用自动更新**（默认关闭）：安装成功并写好 `install.json` 后，运行 `update.ps1 -RegisterAutoUpdate` 登记当前用户的每日计划任务（默认 09:00、任务名 `AutoAtlas Auto Update`）；不会立刻拉 feed 或更新。**登记失败只 warning（安装仍成功、exit 0、不回滚）**；`-SkipCli` 时跳过并 warning。不加此项时不会查找/下载/执行 `update.ps1`、不建任务。见 §2.6。 |
| `-TaskName <name>` | `AutoAtlas Auto Update` | 仅 `-AutoUpdate` 用：计划任务名（透传给 `update.ps1`；不能含引号、`< > ? *` 或控制字符，最多 200 字符）。不加 `-AutoUpdate` 时忽略。 |
| `-TaskTime <HH:mm>` | `09:00` | 仅 `-AutoUpdate` 用：每日本地时间（24 小时制，如 `9:05` 规范为 `09:05`；透传给 `update.ps1`）。非法值使登记失败（只 warning，安装仍 exit 0）。不加 `-AutoUpdate` 时忽略。 |

`-SkipCli -SkipStudio` 或 `-Lite -SkipCli` → 用法错误 exit 2。用 `-?` 或 `Get-Help .\scripts\install.ps1 -Detailed` 查看内置帮助（文件头注释即完整 `.DESCRIPTION` / `.PARAMETER` / `.EXAMPLE`）。

### 2.4 示例

```powershell
# 推荐：轻量安装（约 3.5 MB；仅 CLI + 浏览器 Studio）
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite

# 轻量安装 + 可选登记每日自动更新（默认关闭；不加 -AutoUpdate 就不登记）
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite -AutoUpdate

# 自定义自动更新任务名/时间（仅 -AutoUpdate 时生效；默认 "AutoAtlas Auto Update" / 09:00）
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite -AutoUpdate -TaskName "AutoAtlas Auto Update" -TaskTime 09:00

# 完整安装（默认；CLI + 桌面壳，约 19.4 MB）
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1"

# 轻量 + 自定义目录 + 不动 PATH
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite -InstallDir "D:\Tools\AutoAtlas" -NoPath

# 指定 tag
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite -Tag v0.3.0-preview

# 离线：从本地已下载的目录安装（轻量只需 CLI zip + 对应 SHA 条目）
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite -FromDirectory .\release-assets

# 只装桌面壳 / 仅 CLI（进阶过滤）
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -SkipCli
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -SkipStudio
```

### 2.5 退出码

| 码 | 含义 |
|---|---|
| `0` | 安装成功并已通过 `atlas.exe --version` 验证（`-SkipCli` 时不跑这项） |
| `1` | 下载 / 校验 / 解压 / 布局 / 安装 / 验证失败（已有安装被回滚，或从未被触碰） |
| `2` | 参数或用法错误（在联网、写文件之前返回），例如 `-Lite -SkipCli` |

失败时脚本打印 `Install failed: ...` 并以非 0 退出。正常输出（`==> ...` 步骤、`OK  <zip>  (<bytes> bytes)`、`atlas 0.3.0`、`Studio : not installed (lite: ...)`、`Mode : lite|full`）直接打印到控制台；参数用法错误为红色提示。

### 2.6 可选：自动更新（`-AutoUpdate`；默认关闭）

自动更新**默认不开启**。不加 `-AutoUpdate` 时，安装器不会查找、下载或执行 `update.ps1`，不创建计划任务，也不写 `update-state.json` / `update.log`（行为与之前完全相同）。显式加 `-AutoUpdate` 时：

```powershell
# 推荐：轻量安装 + 登记每日自动更新
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite -AutoUpdate

# 自定义任务名/时间（仅 -AutoUpdate 时生效）
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Lite -AutoUpdate -TaskName "AutoAtlas Auto Update" -TaskTime 09:00
```

流程（只在**安装成功 + `install.json` 写好 + 打印摘要之后**、`exit 0` 之前）：

1. 取 `update.ps1`：优先用与 `install.ps1` 同目录的 `update.ps1`；不存在则从 `https://raw.githubusercontent.com/APImonO/AutoAtlas/main/scripts/update.ps1` 下载到临时文件（用完删除）。
2. 运行子进程：`powershell.exe -NoProfile -ExecutionPolicy Bypass -File <update.ps1> -RegisterAutoUpdate -InstallDir <InstallDir> -TaskName <TaskName> -TaskTime <TaskTime>`（`update.ps1` 自己创建并复核任务、写状态；失败时它清理刚建的任务并 exit 1/2）。
3. 成功：`update.ps1` 被复制到 `<InstallDir>\update.ps1`，写 `<InstallDir>\update-state.json`（`autoupdate.registered=true`、`taskName`、`taskTime`、`schedule=DAILY`、`script`、`action`、`registeredAt`）与 `update.log`，并创建当前用户的每日计划任务；安装器打印任务名、时间、脚本、取消命令与 [docs/UPDATES.md](UPDATES.md)。
4. **失败只 warning**：`warning: installation succeeded, but auto-update was NOT registered: ...` + 手动重试命令（`update.ps1 -RegisterAutoUpdate ...`）；**不回滚已安装文件、不改变 exit 0**——自动更新是增强项，不是安装必需。安装失败/回滚路径不会登记（exit 1）。
5. `-SkipCli`（没有可更新的 CLI）时跳过并 warning；`install.json` 写失败时也跳过。

登记的每日任务（`update.ps1` 的实际行为）：

- 名称默认 `AutoAtlas Auto Update`（`-TaskName` 可改），时间默认**本地 09:00**（`-TaskTime HH:mm` 可改）；每天一次，**当前用户、普通权限、仅在该用户登录时运行**（InteractiveToken）；不保存密码、不需要管理员。
- 动作：`powershell.exe -NoProfile -ExecutionPolicy Bypass -File "<InstallDir>\update.ps1" -InstallDir "<InstallDir>" -Quiet -NoPath`。到点后只读检查 release feed，**有更高版本才调用 `install.ps1` 更新**；按 `install.json.installMode` 保持 Lite / Full；更新时不改 PATH。
- 注册**不拉 feed、不立即更新**；结果与状态看 `<InstallDir>\update-state.json`、`update.log`。
- 取消（删除任务；保留已安装文件与 `update.ps1`）：

  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -UnregisterAutoUpdate
  # 自定义任务名时：再加 -TaskName "<name>" -InstallDir "<InstallDir>"
  ```

  成功会删除该任务并把 `update-state.json.autoupdate.registered` 记为 `false`；任务本不存在也算成功（幂等）。只手工 `schtasks /Delete` 也可以，但 `autoupdate.registered` 不会更新。
- 手动检查 / 手动更新（不影响已登记的任务）：
  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -CheckOnly   # 只读，不写文件
  powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1"              # 有更新才更新
  ```
- 限制（权威/完整见 [docs/UPDATES.md](UPDATES.md) · [English](en/UPDATES.md)）：仅登录时运行，错过时刻不保证补跑；无托盘/通知/进度 UI/后台服务；更新器依赖同源 GitHub feed + SHA-256（**不是签名**，见其安全模型）；更新遇文件占用可能失败（关闭 Studio/桌面端后重试）；`schtasks /TR` 命令长度有限，**过长的 `-InstallDir` 可能使登记失败**（安装器只 warning；换短路径或手动登记）；本机只在 Windows PowerShell 5.1 实测了注册/取消；「`update.ps1` 不在安装器同目录时从 main 下载」的回退分支未实测；未等到点验证自动触发（只验证真实注册、任务 XML 与删除）。

## 3. 安装后布局

**Lite（推荐，`-Lite`）** —— 只有 `bin\` 与 `install.json`：

```
%LOCALAPPDATA%\AutoAtlas\
├─ bin\
│  ├─ atlas.exe            # AutoAtlas CLI（含 `atlas studio . --open` 的浏览器 Studio 入口）
│  ├─ LICENSE.txt
│  ├─ README.txt
│  └─ ui\                  # 随 CLI zip 附带的 Studio 网页静态资源（index.html / style.css / app.js / demo-state.js / i18n.js）
└─ install.json            # installMode: "lite"；components 只有 cli（UTF-8，无 BOM）
```

**Full（默认，不带 `-Lite`）** —— 再多一个 `studio\`：

```
%LOCALAPPDATA%\AutoAtlas\
├─ bin\ ...                # 同上
├─ studio\
│  ├─ autoatlas-desktop.exe
│  ├─ WebView2Loader.dll
│  ├─ LICENSE.txt
│  ├─ README.txt
│  └─ ui\                  # 随 Studio zip 附带的同一套静态资源
└─ install.json            # installMode: "full"；components 有 cli 与 studio
```

- `bin\` 是 CLI zip 的全部内容；`studio\` 是 Studio zip 的全部内容（仅 full）。两个 zip 都把程序文件放在 zip 根（另有 `ui\` 子目录），所以 `ui\` 落在 `bin\ui\`（CLI 包）与 `studio\ui\`（Studio 包）。
- **Lite 不创建 `studio\`**，也不会有 `autoatlas-desktop.exe` / `WebView2Loader.dll`；它不依赖 WebView2。`-Lite` 只选择 CLI zip，即使 Studio zip 与它的校验条目存在也不会下载/解压/提及。
- `atlas studio .` 与桌面壳查找网页资源的顺序：`$env:AUTOATLAS_STUDIO_DIR` → `<项目>\studio` → 可执行文件同目录 `ui\` / `studio\` → 父目录 `ui\` / `studio\ui`（之后才是源码路径与 cwd 后备）。所以 Lite 用 `bin\ui\`，Full 用 `studio\ui\`（或 CLI 的 `bin\ui\`），装好后**不需要源码仓库**即可离线运行。
- Lite 目录之前是 Full：`-Lite` 重装后旧 `studio\` 被移走，只剩 `bin\` + `install.json`；`-SkipStudio`（不带 `-Lite`）不改动已有 `studio\`。
- **只有 `-AutoUpdate` 登记成功后**才会多出：`<InstallDir>\update.ps1`（复制来的更新器）、`update-state.json`（`autoupdate` 状态）、`update.log`。默认未启用（或登记失败）时这些文件不存在；它们随安装目录一起卸载，只想停每日任务见 §2.6 / §9。

`install.json` 字段（真实值，不伪造）：

| 字段 | 例 | 含义 |
|---|---|---|
| `schemaVersion` | `1` | 元数据格式版本 |
| `product` / `version` / `tag` / `channel` | `AutoAtlas` / `0.3.0` / `v0.3.0-preview` / `preview` | 产品、zip 名里的版本、请求的 tag、通道 |
| `installMode` | `lite` 或 `full` | 请求的安装模式：`-Lite` → `lite`；否则 `full`（`-SkipCli` / `-SkipStudio` 是进阶组件过滤，不改变该值；实际装了哪些组件以 `components` 为准） |
| `installedAt` | `2027-01-01T17:43:58Z` | 本次安装完成的 UTC 时间 |
| `installDir` | `C:\...\AutoAtlas` | 安装根目录（绝对路径） |
| `source` | `github-release` 或 `directory` | 在线下载 / `-FromDirectory` |
| `path.state` | `added` / `already-present` / `skipped` / `error` | 本次对 User PATH 做了什么 |
| `path.binDir` | `C:\...\AutoAtlas\bin` | 加入 PATH 的目录（`-SkipCli` 时为 `null`） |
| `versionOutput` | `atlas 0.3.0` | 实际运行 `atlas.exe --version` 的输出（`-SkipCli` 时为 `null`） |
| `components.cli` | `{asset, sha256, bytes, files[]}` | CLI zip 文件名、校验和、字节数、安装的文件（含 `ui/...`）。Lite 只有这一项 |
| `components.studio` | 同上 | **仅 Full** 有；Lite 下该字段不存在（`null`） |

## 4. PATH 策略

- 默认只改 **User** PATH：读取 `[Environment]::GetEnvironmentVariable('Path','User')`；若 `$InstallDir\bin` 尚未出现（大小写不敏感，忽略结尾 `\`、引号与 `%VARS%` 展开后比较），就追加到末尾并用 `[Environment]::SetEnvironmentVariable('Path', ..., 'User')` 写回。已有则不重复写。
- 不修改系统（Machine）PATH，不需要管理员。Lite 与 Full 都会把 `bin` 加入 User PATH（`-NoPath` 除外）。
- **`-NoPath` 完全不读不写 User PATH**；`-SkipCli` 也跳过 PATH。
- 已经打开的终端/进程不会自动刷新 PATH：请**开一个新终端**；或在当前会话临时 `$env:Path = "$env:LOCALAPPDATA\AutoAtlas\bin;$env:Path"`。
- 若写 PATH 失败（例如被策略限制），脚本给 warning、安装仍完成（exit 0）；按提示手动把 `bin` 加到用户 PATH，或直接用完整路径。
- 若 `-InstallDir` 含 `;`、`"` 等不能进 PATH 的字符且未加 `-NoPath`，脚本以 exit 2 拒绝——换目录或加 `-NoPath`。

## 5. 安装后自检

```powershell
atlas --version                                          # atlas 0.3.0
& "$env:LOCALAPPDATA\AutoAtlas\bin\atlas.exe" audit .    # 不依赖 PATH 的写法
Get-Content "$env:LOCALAPPDATA\AutoAtlas\install.json" -Raw | ConvertFrom-Json | Select-Object installMode
Get-ChildItem "$env:LOCALAPPDATA\AutoAtlas\bin\ui" -Name  # index.html / style.css / app.js / demo-state.js / i18n.js
atlas studio . --open                                    # 新的 CLI 构建：起服务并打开默认浏览器；失败会打印 URL
# 仅当安装时用了 -AutoUpdate：
schtasks /Query /TN "AutoAtlas Auto Update" /FO LIST /V  # 应能看到当前用户的每日任务
Get-Content "$env:LOCALAPPDATA\AutoAtlas\update-state.json" -Raw | ConvertFrom-Json   # autoupdate.registered / taskName / taskTime
```

- `atlas.exe --version` 应输出 `atlas 0.3.0`，exit 0。
- `install.json.installMode` 为 `lite` 或 `full`；`components.*.sha256` 应与 release 的 `SHA256SUMS.txt` / `manifest.json` 一致；`versionOutput` 是实际输出。
- Lite：只有 `bin\ui\index.html`（无 `studio\`、无 `studio\ui`）；Full：`bin\ui\index.html` 与 `studio\ui\index.html` 都存在。
- 若 `atlas studio . --open` 报 `unexpected argument '--open'`：你的 CLI 是刷新前的旧快照，用 `atlas studio .` 并手动打开它打印的 URL，或重装最新 release。
- 未用 `-AutoUpdate` 时不应出现 `update.ps1` / `update-state.json` / `update.log`，也不应有名为 `AutoAtlas Auto Update` 的新任务（除非你以前手动登记过）。

## 6. 手动 zip 安装（不用脚本）

1. 从 [Releases](https://github.com/APImonO/AutoAtlas-releases/releases/tag/v0.3.0-preview) 下载 `SHA256SUMS.txt` 与 zip 到同一目录：
   - **轻量（推荐）**：只需 `AutoAtlas-CLI-v0.3.0-windows-x64.zip`（约 3.50 MB）。
   - 完整：再加 `AutoAtlas-Studio-v0.3.0-windows-x64.zip`（约 15.9 MB）。
   若 GitHub 附件更新滞后，以分发仓库 `releases/v0.3.0/SHA256SUMS.txt` 为准。
2. 校验（与 `SHA256SUMS.txt` 中对应行比较，十六进制大小写不敏感）：
   ```powershell
   cd $env:USERPROFILE\Downloads
   Get-Content .\SHA256SUMS.txt
   Get-FileHash .\AutoAtlas-CLI-v0.3.0-windows-x64.zip -Algorithm SHA256
   # 完整安装再校验：Get-FileHash .\AutoAtlas-Studio-v0.3.0-windows-x64.zip -Algorithm SHA256
   # 备选：certutil -hashfile .\AutoAtlas-CLI-v0.3.0-windows-x64.zip SHA256
   ```
   **不匹配就不要解压。**
3. 解压到推荐布局（zip 根即程序文件，另有 `ui\` 子目录）：
   ```powershell
   $dest = "$env:LOCALAPPDATA\AutoAtlas"
   Expand-Archive .\AutoAtlas-CLI-v0.3.0-windows-x64.zip -DestinationPath "$dest\bin" -Force
   # 仅完整安装还需要：
   # Expand-Archive .\AutoAtlas-Studio-v0.3.0-windows-x64.zip -DestinationPath "$dest\studio" -Force
   & "$dest\bin\atlas.exe" --version
   ```
   手动解压不会生成 `install.json`（它由脚本写）。轻量手动安装**不要**解压 Studio zip，也不需要 WebView2。
4. 加入 PATH（二选一）：系统属性 → 环境变量 → 用户变量 `Path` 添加 `%LOCALAPPDATA%\AutoAtlas\bin`，然后开新终端；或不改 PATH，每次写完整路径 `& "$env:LOCALAPPDATA\AutoAtlas\bin\atlas.exe" audit .`。
5. 想保留脚本的校验/回滚/`install.json` 但完全离线：见 §7 `-FromDirectory`（`-Lite` 只需 CLI zip）。

## 7. 离线安装与校验说明

- `-FromDirectory <dir>` 要求目录里有 `SHA256SUMS.txt` 与所需的 zip；脚本把文件**复制到临时目录后再校验/解压**；完全不访问网络。
  - `-Lite`：只需要 `AutoAtlas-CLI-...zip` 与它的校验条目（Studio zip / Studio 校验条目均可缺省）。
  - 默认 Full：需要 CLI zip 与 Studio zip 两条都在。
- `SHA256SUMS.txt` 格式：每行 `<64 位十六进制 SHA-256><空白><文件名>`（可选 `*` 前缀，兼容 `sha256sum` 输出）；文件名只接受纯文件名（不含 `/`、`\`、`..`）。
- 脚本从 `SHA256SUMS.txt` 按名字模式挑选（被选中的每种必须**恰好一条**）：
  - CLI：`AutoAtlas-CLI-v<major>.<minor>.<patch>-windows-x64.zip`
  - Studio：`AutoAtlas-Studio-v<major>.<minor>.<patch>-windows-x64.zip`（**仅 Full**）
  缺失 → 失败；多于一条 / 同名校验和冲突 / 行格式坏 → 失败。Lite 不会要求 Studio 条目。
- 所有本次要安装的 zip 都校验通过后，才开始解压；解压前还会拒绝含 `..` 或绝对路径条目的 zip。任一不匹配 → exit 1，**不创建/不改动安装目录**。
- 校验和来自同一个 release 的 `SHA256SUMS.txt`：能发现下载损坏/被替换，但不是签名，不能防御 release 账号本身被攻破；预览版 exe 未签名，SmartScreen 可能提示。
- 目录布局（自测用脚本，当前 `ALL PASS: 218 checks passed`）：
  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\test-install.ps1 -FromDirectory D:\Project\repository\AutoAtlas-releases\releases\v0.3.0
  ```
  该脚本**全部用 `-FromDirectory` + `-NoPath`**，不联网、不改 User PATH（仅比较运行前后的 User PATH 值）。覆盖：Full 全新安装、zip 内全部文件（含 `ui\` 静态资源）保留、`bin\ui` / `studio\ui` 布局、`install.json`（`installMode`）、幂等重装、篡改 zip、篡改/缺失校验和、缺 zip、`-SkipCli` / `-SkipStudio`、用法错误 exit 2、安装后验证失败回滚、安装后的 `bin\atlas.exe studio` 能启动并对外提供自带 UI（`/api/health` → `ok:true`，`assets:` 指向 `<InstallDir>\bin\ui`）；**Lite**：仅 CLI-only 源目录也能装（不需要 Studio zip/校验条目）、对含 Studio 的完整源目录也不选择/不提及 Studio zip、`-Lite -SkipCli` → exit 2、安装目录只有 `bin\` + `install.json`（无 `studio\`、无 desktop exe / WebView2Loader.dll）、`installMode:"lite"` 且无 `components.studio`、`bin\ui` 起服务（`/api/health` 200、`/app.js` 字节与 `bin\ui\app.js` 一致、`assets:` → `<InstallDir>\bin\ui`）、Lite 幂等重装与篡改拒绝、Full→Lite 切换移除旧 `studio\`；**`-AutoUpdate`（默认关闭）**：不带 flag 时同目录的诱饵 `update.ps1` **不会被执行**、安装目录无 `update.ps1`/`update-state.json`/`update.log`、默认任务名不存在；`-Lite -AutoUpdate -TaskName <唯一测试名> -TaskTime 09:07` 真实登记当前用户每日任务（`schtasks /Query` 存在 + `/XML` 含 `<DaysInterval>1</DaysInterval>`、`T09:07:00`、`<Command>powershell.exe</Command>`、`-Quiet -NoPath`、`InteractiveToken`），`update.ps1` 复制到 `<InstallDir>` 且与 `scripts/update.ps1` 字节一致，`update-state.json.autoupdate` 记录 `registered=true/taskName/taskTime/DAILY/script/action`，installer 输出任务名 + `-UnregisterAutoUpdate` + `docs/UPDATES.md`；`update.ps1 -UnregisterAutoUpdate` 后任务消失、`registered=false`、已装文件保留；非法 `-TaskTime` / 非法 `-TaskName` 时安装仍 **exit 0**、warning 含「installation succeeded, but auto-update was NOT registered」+ 手动重试命令、已装文件完整、无任务/无状态；安装失败（篡改 zip）→ exit 1 且不登记；Full + `-AutoUpdate` 同样成功（`installMode=full`、`21:43` 的 XML、取消后清理）；以及 User PATH 未变、无暂存/备份残留。预期最后一行 `ALL PASS: 218 checks passed`（Windows PowerShell 5.1 + 281-test zip 实测，约 34s）。
  注意：测试**不**依赖 `--open`（仍只用 `atlas studio .` 验证起服；`--open` 由独立手测覆盖，见 §11）；`-AutoUpdate` 测试使用**短临时目录 + 唯一临时任务名**（Task Scheduler `/TR` 有长度限制），每个用例 `finally` 里 `schtasks /Delete` 兜底清理，**不会注册默认任务名**（`AutoAtlas Auto Update` 存在性前后对比应保持不变）。

## 8. 从源码构建

前置：Rust 工具链（`cargo`；Windows GNU 目标另需 MinGW 的 dlltool/gcc，见 README）。在仓库根：

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
cargo build --release                                    # → target\release\atlas.exe
cargo test                                               # 当前 main：281 tests（以本地实跑为准）
cargo build --release --manifest-path desktop/Cargo.toml # → desktop\target\release\autoatlas-desktop.exe（+ WebView2Loader.dll）
```

- 从源码运行时 `atlas studio` 使用仓库里的 `studio\` 资源；源码运行 / 开发见 [README「从源码运行 / 5 分钟快速开始」](../README.md)、[desktop/README.md](../desktop/README.md)、[studio/README.md](../studio/README.md)。
- `--open` 的源码在 `src/main.rs` / `src/studio.rs`（Windows 用 `cmd /C start "" <url>`；macOS `open`；Linux `xdg-open`），自 `f05b15c` 构建起可用。
- 工具链、构建耗时等记录：[docs/DESKTOP_RELEASE.md](DESKTOP_RELEASE.md)。

## 9. 升级与卸载

**升级**：重跑同一个安装命令（或 `-Tag` 换 tag）。脚本会校验新包 → 解压到 staging → 把所选组件整体换入 → 验证 `atlas --version`；旧目录在新版验证通过后删除。失败自动回滚旧目录。建议先关闭正在运行的 Atlas Studio / 桌面端；若旧文件被占用无法删除，脚本会保留 `.autoatlas-backup-*` 并 warning，关闭程序后可手动删该目录。
> 自动更新**默认关闭**；没有登记任务时，只有你重跑安装脚本才会升级（安装器本身不做版本检查/自动下载）。每次成功安装都会更新 `install.json`。

**自动更新（可选，默认关闭）**：
- 安装时登记：`install.ps1 -AutoUpdate`（可配 `-TaskName` / `-TaskTime`；见 §2.6）。登记后每天在本地 `TaskTime`（默认 09:00）运行 `update.ps1 -Quiet -NoPath`：读 release feed，有更高版本才按 `install.json.installMode`（Lite / Full）调用 `install.ps1` 更新，并把结果写入 `update-state.json` / `update.log`；只在用户登录时运行。
- 已安装后再登记：`powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -RegisterAutoUpdate`（可加 `-TaskName` / `-TaskTime`；也可运行仓库 `scripts\update.ps1`，或重新运行 `install.ps1 -AutoUpdate`）。手动检查：`...\update.ps1 -CheckOnly`（只读，不写文件）；手动更新：直接运行 `...\update.ps1`（有更新才更新）。
- 取消每日任务（不卸载产品，也不删除 `update.ps1`）：
  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -UnregisterAutoUpdate
  # 自定义任务名时：再加 -TaskName "<name>" -InstallDir "<InstallDir>"
  ```
  成功后任务被删除、`update-state.json.autoupdate.registered` 记 `false`；任务不存在也算成功。
- 升级时任务会保留（任务名不变；每次注册会用当前版本覆盖 `<InstallDir>\update.ps1`）。Lite ↔ Full 切换后，更新器按新的 `install.json.installMode` 工作。
- 完整机制/参数/安全边界：[docs/UPDATES.md](UPDATES.md)（[English](en/UPDATES.md)）。

**Lite ↔ Full 切换**：
- Full → Lite：重跑带 `-Lite` 的命令。只下 CLI zip；新 CLI 验证通过后旧 `studio\` 被移除，`install.json` 改为 `installMode:"lite"`、无 `studio` 组件。
- Lite → Full：重跑不带 `-Lite` 的命令（约 19.4 MB），补装 `studio\` 并写回 `installMode:"full"`。
- 只想暂不装桌面而保留旧 `studio\`：用 `-SkipStudio`（不改变 `installMode` / 不删旧目录）——一般不建议，除非你知道自己在做什么。

**卸载**（脚本不提供 uninstall 命令）：
1. 若登记过自动更新：**先取消每日任务**（`update.ps1 -UnregisterAutoUpdate`，见上）；只删目录而留下任务会让计划任务每天指向不存在的脚本。然后关闭 Atlas Studio 浏览器服务 / `autoatlas-desktop.exe`；
2. 删除 `%LOCALAPPDATA%\AutoAtlas`（或你自定义的 `-InstallDir`）。Lite 只有 `bin\` 与 `install.json`（以及启用过自动更新时的 `update.ps1` / `update-state.json` / `update.log`）；
3. 从**用户 PATH** 移除 `...\AutoAtlas\bin` —— 图形界面：系统属性 → 环境变量 → 用户变量 `Path`；或 PowerShell：
   ```powershell
   $bin = (Join-Path $env:LOCALAPPDATA 'AutoAtlas\bin').TrimEnd('\')
   $old = [Environment]::GetEnvironmentVariable('Path', 'User')
   $new = (@($old -split ';' | Where-Object { $_ -and ($_.Trim().Trim('"').TrimEnd('\') -ne $bin) })) -join ';'
   if ($new -ne $old) { [Environment]::SetEnvironmentVariable('Path', $new, 'User') }
   ```
   然后重开终端。脚本从未写注册表卸载项、开始菜单快捷方式或系统 PATH。

## 10. 故障排查

| 现象 | 处理 |
|---|---|
| 运行 `.ps1` 被 ExecutionPolicy 拦截 | 用本文的 `powershell -NoProfile -ExecutionPolicy Bypass -File ...`（只对该进程生效）；或 `Set-ExecutionPolicy -Scope Process Bypass`。不要为此降低整机策略。 |
| SmartScreen / 「Windows 已保护你的电脑」 | preview 二进制**未签名**。确认下载来源与 SHA-256 后再选择「更多信息 → 仍要运行」；不信任就不要运行。 |
| 新终端里 `atlas` 不是可识别的命令 | 确认开的是**新**终端；`[Environment]::GetEnvironmentVariable('Path','User')` 应包含 `%LOCALAPPDATA%\AutoAtlas\bin`；或先用完整路径 `& "$env:LOCALAPPDATA\AutoAtlas\bin\atlas.exe" --version`。若安装时用了 `-NoPath`，PATH 本就不会变。 |
| `atlas studio . --open` 报 `unexpected argument '--open'` | 你的 CLI 是加入 `--open` 之前的构建（旧 release 快照 / 旧的 `-FromDirectory` 目录）。用 `atlas studio .` 并手动打开它打印的 `http://127.0.0.1:4317/`，或重装下一次 release 刷新的 CLI（`-Lite` 只需约 3.5 MB）。 |
| `--open` 没有打开浏览器 / 看到 `warning: could not open the default browser ...` | 手动打开终端打印的 URL（默认 `http://127.0.0.1:4317/`）；`--port 4320` 换端口。自动打开在 Windows 已实现（下一次刷新构建起）；macOS/Linux 的 `open` / `xdg-open` 未实测。 |
| 用 `-Lite` 后找不到 `studio\autoatlas-desktop.exe` / 没有桌面窗口 | **预期**：Lite 不含桌面壳（也不需要 WebView2）。用浏览器 Studio：`atlas studio . --open`；想要原生窗口/离线桌面应用请重跑不带 `-Lite` 的完整安装（约 19.4 MB）。 |
| 用 `-Lite` 后旧的 `studio\` 还在 | 仅当旧桌面程序占用文件导致移除失败时会发生（脚本有 warning）。关闭 `autoatlas-desktop.exe` 后删除 `%LOCALAPPDATA%\AutoAtlas\studio`；或先运行 `-Lite` 前关闭桌面端。 |
| `atlas studio .` / 桌面端报 `Atlas Studio assets not found` | 确认随包的 `bin\ui\index.html` 存在（Lite 只有这一份；Full 还有 `studio\ui\index.html`）。若你手动解压漏了 `ui\`，重新解压整个 zip；也可以用 `$env:AUTOATLAS_STUDIO_DIR = "<含 index.html 的目录>"` 显式指定。 |
| Studio 桌面窗口打不开 / 白屏 | 只有 Full 才装桌面壳。确认已装 Microsoft Edge **WebView2 Runtime**；`autoatlas-desktop.exe` 与 `WebView2Loader.dll` 在同一目录；改用 Lite 的浏览器版 `atlas studio . --open` 对照。 |
| 启动桌面端后它检查的不是我的项目 | 桌面端第一个参数是项目根：`autoatlas-desktop.exe D:\path\to\project`，或设 `AUTOATLAS_PROJECT_ROOT`；未给时默认指向构建机的示例仓库（通常不存在）。 |
| 端口 4317 被占用 | `atlas studio . --open --port 4320`（或其它空闲端口），打开对应 URL。 |
| 下载失败 / 连不上 GitHub | 换网络或走离线：轻量只需手动下载 `AutoAtlas-CLI-...zip` + `SHA256SUMS.txt` 到同一目录，再 `install.ps1 -Lite -FromDirectory <dir>`；完整安装再加 Studio zip。 |
| 装完后没有 `bin\ui` / `studio\ui`，或缺少 `auto-prompt` / `auto-rewrite` / `evidence` / `proof` 等命令，或 Studio 没有自动草稿区（`#auto-section`） | GitHub Release 附件可能滞后于分发仓库（拿到的是旧快照，如 226/267-test 包）。从分发仓库取最新的 `SHA256SUMS.txt` + zip 用 `-FromDirectory` 安装（Lite 只需 CLI zip）；或等维护者更新 release 附件。不要绕过 SHA-256 校验。 |
| `SHA256 mismatch` / `does not list ...` / `missing release asset` | 附件不完整或不是同一批：从同一 release 重新下载 `SHA256SUMS.txt` 与所需 zip（Lite 只需 CLI 条目；若 SHA 文件没有 CLI 条目也会报 `does not list an AutoAtlas-CLI`）。不要绕过校验。 |
| 重装时旧 exe 被占用 | 关闭正在运行的 `atlas studio` / `autoatlas-desktop.exe` 后重试。安装失败会回滚；残留 `.autoatlas-backup-*` 可在关闭后删除。 |
| 校验通过但 `--version` 不是预期 / 验证失败 | 脚本 exit 1 并回滚；核对 `-Tag` 与资产是否对应、`install.json.versionOutput`，把完整输出反馈给维护者。 |
| `-AutoUpdate` 打印 `warning: installation succeeded, but auto-update was NOT registered: ...` | **安装已成功**（文件完整、exit 0），只是每日任务没登记。按 warning 中的 `Manual retry: ... update.ps1 -RegisterAutoUpdate -InstallDir ... -TaskName ... -TaskTime ...` 重试；检查 `-TaskTime` 是 `HH:mm` 24 小时制、`-TaskName` 不含引号/`< > ? *`。也可直接重跑 `install.ps1 ... -AutoUpdate`，或手动 `scripts\update.ps1 -RegisterAutoUpdate`。 |
| 已用 `-AutoUpdate` 但到点没有更新 / 找不到任务 | 任务只在**当前用户登录时**运行（InteractiveToken），错过的时刻不保证补跑。`schtasks /Query /TN "AutoAtlas Auto Update" /FO LIST /V` 看任务；`update-state.json` / `update.log`（`<InstallDir>`）看结果；手动 `update.ps1 -CheckOnly` 检查 feed 是否可达（需能访问 GitHub raw）。无托盘/通知/进度 UI。 |
| 想关闭自动更新（不卸载） | `powershell -NoProfile -ExecutionPolicy Bypass -File "<InstallDir>\update.ps1" -UnregisterAutoUpdate`（自定义任务名再加 `-TaskName "<name>" -InstallDir "<InstallDir>"`）。会删除计划任务、`autoupdate.registered=false`；保留已装文件与 `update.ps1`（仍可手动更新）。若已删掉目录：用仓库 `scripts\update.ps1 -UnregisterAutoUpdate -TaskName "AutoAtlas Auto Update"`，或在任务计划程序里删除该任务。 |
| `-AutoUpdate` 登记失败，warning 里出现 `schtasks` / 命令行长度相关错误 | `schtasks /TR` 有长度上限：`-InstallDir` 太长可能导致失败。改用较短安装路径（默认 `%LOCALAPPDATA%\AutoAtlas`）重跑 `-AutoUpdate` 或手动 `update.ps1 -RegisterAutoUpdate`；安装本身不受影响。 |
| 没加 `-AutoUpdate` 却看到 `update.ps1` / `update-state.json` | 只可能来自以前显式 `-AutoUpdate` 或手动登记（安装器不会自动删除已有更新文件/任务；普通安装也不会创建它们）。要停用：`update.ps1 -UnregisterAutoUpdate`；不需要时可删 `update.log` / `update-state.json`。 |

## 11. 限制（诚实标注）

- Windows x64 **preview**：仅此平台有预编译包；行为与 CLI 契约可能变化。
- **未签名**：无 Authenticode 签名，SmartScreen 可能拦截；`SHA256SUMS.txt` 不是签名。
- **无 MSI/NSIS 安装包 / 无系统级安装 / 无单实例 / 无卸载程序**（卸载见 §9）。**自动更新默认关闭**：仅显式 `-AutoUpdate`（或手动 `scripts/update.ps1 -RegisterAutoUpdate`）才登记当前用户每日任务；没有默认开启的更新、无常驻服务/托盘/通知/进度 UI；任务只在用户登录时运行、错过时刻不补跑；同源 HTTPS feed + SHA-256 是完整性校验，**不是签名**（详见 [docs/UPDATES.md](UPDATES.md)）。
- **`--open` 的当前状态**：已随 `f05b15c` 刷新的构建发布（Windows 用默认浏览器；macOS `open` / Linux `xdg-open` 未实测）。本机实测：`atlas studio --help` 列出 `--open`；`atlas studio . --open --port 4397` 正常起服（`/api/health` 200、stderr 无 warning，浏览器进程数 15→17 说明默认浏览器被拉起）；安装后的 `/`、`/app.js`、`/style.css`、`/i18n.js`、`/demo-state.js` 均由 `bin\ui` 提供且 sha 与本地一致。旧快照若报 `unexpected argument '--open'`，用 `atlas studio .` 手动打开打印的 URL。自动化测试**不依赖** `--open`（`test-install.ps1` 仍用 `atlas studio .` 验证起服）。
- **Lite 的验证范围**：`-Lite` 离线路径已实测（`ALL PASS: 218 checks passed` 中含 Lite 覆盖：CLI-only 源、不选择 Studio zip、无 desktop 组件、`bin\ui` 起服、篡改拒绝、幂等、Full→Lite 切换、User PATH 未变）；**在线 `-Lite` 也已实测**：exit 0、约 5s，日志只有 `Downloading AutoAtlas-CLI-v0.3.0-windows-x64.zip` 一行（没有请求 Studio zip），校验 3,502,342 B 通过，装后 `installMode:"lite"`、无 `studio\`、`bin\ui` 齐全、`atlas --version` → `atlas 0.3.0`。
- **自动更新接入（`-AutoUpdate`）的验证范围**：`ALL PASS: 218 checks passed` 中新增 66 项：无 flag 时诱饵 `update.ps1` 不执行、不产生 update 文件/默认任务；`-Lite -AutoUpdate` 真实登记（唯一临时任务名 + 短临时目录，因 `schtasks /TR` 有长度上限）→ 任务 `/Query` 存在 + `/XML` 检查每日触发时间、`powershell.exe`、`-Quiet -NoPath`、`InteractiveToken`；`update.ps1` 复制且与 `scripts/update.ps1` 字节一致；`update-state.json.autoupdate` 记录 `registered=true/taskName/taskTime/DAILY/script/action`；安装器输出任务名、`-UnregisterAutoUpdate`、`docs/UPDATES.md`；`update.ps1 -UnregisterAutoUpdate` 后任务消失、`registered=false`、已装文件保留；非法 `-TaskTime` / 非法 `-TaskName` → update.ps1 退出非 0 → 安装器只 warning、**exit 0**、已装文件完整、无任务/无状态；安装失败（篡改 zip）→ exit 1 且不登记；Full + `-AutoUpdate` 同样成功。每个用例 `finally` 用 `schtasks /Delete` 兜底清理，测试结束无测试任务残留、默认 `AutoAtlas Auto Update` 未被创建；全程 `-NoPath`、`-FromDirectory` 离线。
- **未验证/未覆盖（自动更新接入）**：Task Scheduler 被策略禁止或 `schtasks.exe` 缺失时真实创建失败 → 安装器 warning/exit 0 的路径未单独实测（`-AutoUpdate` 的失败分支是用 `update.ps1` 参数校验 exit 2 实测的；`update.ps1` 创建失败走同一个 warning 分支）；`update.ps1` 不在 `install.ps1` 同目录时从 main raw 下载的回退分支未实测；计划任务到点自动触发/真实在线 feed 更新未等待验证（只验证了真实注册、XML 与取消）；PS7 未实测；`update.ps1` 自身行为/限制见 [docs/UPDATES.md](UPDATES.md)。
- 在线下载路径已实测（最新 `f05b15c` 体验刷新，281 tests，2027-01-01）：**`-Lite` 在线** exit 0（约 4s，只下 CLI zip 3,502,342 B / sha256 `2a351490…34f1d`；5 个 ui 文件含 `i18n.js`；`atlas studio --help` 含 `--open`）；**Full 在线** exit 0（约 9s，两个 zip：CLI 3,502,342 B / sha256 `2a351490215becf31d2d949e32f162daae30ef31af712c18eea96fa600734f1d` + Studio 15,940,115 B / sha256 `497e01a402e22292d0422f17a86047f6f1d11d82df13d5f36d04fdab926c41c9`；`bin\ui` 与 `studio\ui` 各 5 文件、desktop 在；`atlas.exe` sha256 `a8db8173…0d93`）。**以 GitHub Release 实际附件为准**：若发布页附件滞后于分发仓库（例如缺少 `ui\`、`atlas proof`、Studio 的自动草稿区或 `--open`，或是旧快照），拿到的就是旧包；请从分发仓库取最新 `SHA256SUMS.txt` + zip 用 `-FromDirectory` 安装，或等维护者更新附件。上传中途若 `SHA256SUMS.txt` 已更新而 zip 尚未传完，脚本会按预期 `SHA256 mismatch` exit 1、不解压、不留安装目录（实测过一次）。
- 仅在本机 Windows PowerShell 5.1.26100 实测；脚本避开 PowerShell 7 专有语法，但本机没有 pwsh 7 可实跑。
- raw 安装脚本 URL 已生效：实测 `Invoke-WebRequest` 下载成功（与仓库脚本字节一致），online 安装与离线安装分别实测成功；构建机网络偶发抖动，未把「raw 下载 → 在线安装」作为单条命令连续跑完。
- 使用层面的 preview 限制（真实 LLM C3 未实现、auto-rewrite 需本地 agent 等）见 [USAGE.md](USAGE.md)；Studio 的完整功能与边界见 [studio/README.md](../studio/README.md)、[desktop/README.md](../desktop/README.md)。

## 12. 相关链接

- [README](../README.md) · [USAGE.md](USAGE.md) · [RESULTS_SUMMARY.md](RESULTS_SUMMARY.md) · [结构图](assets/autoatlas-architecture.svg)
- [GitHub Release v0.3.0-preview](https://github.com/APImonO/AutoAtlas-releases/releases/tag/v0.3.0-preview) · [AutoAtlas-releases](https://github.com/APImonO/AutoAtlas-releases)
- [docs/UPDATES.md](UPDATES.md)（自动更新：机制/注册/取消/安全边界；[English](en/UPDATES.md)）
- [docs/DESKTOP_RELEASE.md](DESKTOP_RELEASE.md) · [docs/AUTO_PROMPT.md](AUTO_PROMPT.md) · [docs/AUTO_REWRITE.md](AUTO_REWRITE.md) · [docs/ATLAS_LINK.md](ATLAS_LINK.md) · [docs/MCP_TOOLS.md](MCP_TOOLS.md) · [docs/EVIDENCE_CHAIN.md](EVIDENCE_CHAIN.md) · [docs/CHANGE_PROOF.md](CHANGE_PROOF.md)
