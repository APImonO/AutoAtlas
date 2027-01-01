# 安装 AutoAtlas（Windows x64 preview）

> 适用版本：**v0.3.0-preview**（源码 main `636a704`，281 tests；2027-01-01 最终刷新构建，tag 与 GitHub Release 对齐）。
> 相关：[README](../README.md) · [USAGE.md](USAGE.md)（3 分钟上手） · [RESULTS_SUMMARY.md](RESULTS_SUMMARY.md) · [结构图](assets/autoatlas-architecture.svg) · [AutoAtlas-releases](https://github.com/APImonO/AutoAtlas-releases)

## 1. 支持范围与前置条件

| 项 | 说明 |
|---|---|
| 平台 | Windows 10/11 **x64**（preview；其它平台/架构暂无预编译包） |
| PowerShell | Windows PowerShell **5.1** 或 PowerShell **7**；脚本只用内置 cmdlet，无第三方模块 |
| 权限 | 普通用户即可，**不需要管理员**（默认装到 `%LOCALAPPDATA%\AutoAtlas`） |
| 网络（一键安装） | 能访问 GitHub（`github.com` / release 附件下载）；离线安装用 `-FromDirectory`，见 §7 |
| 外部工具 | 安装脚本**不依赖** `gh` / `git` / `curl.exe`，只用 `Invoke-WebRequest` / `Get-FileHash` / `Expand-Archive` 等内置能力 |
| Studio | 浏览器版只需现代浏览器；桌面版需要 Microsoft Edge **WebView2 Runtime**（Windows 11 通常已自带，Windows 10 可从 Microsoft 安装） |
| 状态 | **preview、未代码签名、无自动更新**；没有 MSI/NSIS 安装包 |

> 安装脚本只做「同一 release 的 `SHA256SUMS.txt` 校验通过后才解压」。SHA-256 校验和不是代码签名，也不构成安全审计。

## 2. 推荐：一键安装（PowerShell 5.1 / 7）

把脚本下载成文件再运行——**不要把远端脚本直接管道给 `iex`**：

```powershell
Invoke-WebRequest -Uri "https://raw.githubusercontent.com/APImonO/AutoAtlas/main/scripts/install.ps1" -OutFile "$env:TEMP\install-autoatlas.ps1"
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1"
```

- PowerShell 7 把 `powershell` 换成 `pwsh` 即可。
- 建议先 `Get-Content "$env:TEMP\install-autoatlas.ps1"` 读一遍再运行；脚本就是仓库里的 [scripts/install.ps1](../scripts/install.ps1)。
- 该 raw URL 已随 `main` 生效：2027-01-01 实测 `Invoke-WebRequest` 下载成功，所得脚本字节与仓库 `scripts/install.ps1` 一致（23,856 B，sha256 `e80e942d…c5022`）。若 `Invoke-WebRequest` 因网络临时失败可重试，或按 §6 手动 zip / 克隆仓库后直接跑 `scripts\install.ps1`。

默认行为（`-Tag v0.3.0-preview`）：

1. 从 GitHub Release `v0.3.0-preview` 下载 `SHA256SUMS.txt` 与两个 zip 到临时目录：
   - `AutoAtlas-CLI-v0.3.0-windows-x64.zip`
   - `AutoAtlas-Studio-v0.3.0-windows-x64.zip`
2. 按 `SHA256SUMS.txt` 逐个比较 SHA-256；**全部通过后才解压**。任一缺失/不匹配立即失败（exit 1）、不解压、不动已有安装。
3. 解压到 `%LOCALAPPDATA%\AutoAtlas` 下的 staging 目录，再整体换入 `bin\` 与 `studio\`（zip 内全部文件原样保留，包括随包的 `ui\` 网页资源）。
4. 运行安装后的 `atlas.exe --version`，确认输出含版本号 `0.3.0`；失败则回滚到旧目录。
5. 把 `%LOCALAPPDATA%\AutoAtlas\bin` 追加到**用户 PATH**（已有则不重复；不改系统 PATH）。
6. 写 `install.json`（安装元数据）。

安装完成后开一个**新终端**：

```powershell
atlas --version        # atlas 0.3.0
atlas audit .          # 在你要检查的仓库里运行；退出码 0 通过 / 1 阻断 / 2 错误
atlas studio .         # 默认端口 4317 → 浏览器打开 http://127.0.0.1:4317/
```

### 2.1 参数

| 参数 | 默认 | 说明 |
|---|---|---|
| `-Tag <tag>` | `v0.3.0-preview` | 要安装的 GitHub Release tag。资产名固定为 `AutoAtlas-CLI-v0.3.0-windows-x64.zip` / `AutoAtlas-Studio-v0.3.0-windows-x64.zip`（文件名里的版本号与 tag 不必相同）。只允许 `[A-Za-z0-9._-]`。 |
| `-InstallDir <dir>` | `%LOCALAPPDATA%\AutoAtlas` | 安装根目录。只替换其下的 `bin\` 与 `studio\`，不动目录里的其它文件。 |
| `-NoPath` | 关 | **完全不读不写** User PATH；打印的命令改用完整路径。 |
| `-FromDirectory <dir>` | 无 | 离线/本地安装：从该目录读 zip 与 `SHA256SUMS.txt`，**不联网**；仍强制 SHA-256。 |
| `-SkipStudio` | 关 | 只装 CLI（不创建 / 不改动 `studio\`）。 |
| `-SkipCli` | 关 | 只装 Studio（不创建 / 不改动 `bin\`，不改 PATH，不跑 `--version` 检查）。 |

`-SkipCli -SkipStudio` 同时给出 → 用法错误 exit 2。用 `-?` 或 `Get-Help .\scripts\install.ps1 -Detailed` 查看内置帮助（文件头注释即完整 `.DESCRIPTION` / `.PARAMETER` / `.EXAMPLE`）。

### 2.2 示例

```powershell
# 自定义目录 + 不动 PATH
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -InstallDir "D:\Tools\AutoAtlas" -NoPath

# 指定 tag
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -Tag v0.3.0-preview

# 只装 CLI / 只装 Studio
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -SkipStudio
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -SkipCli

# 从本地已下载的目录离线安装（不联网）
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:TEMP\install-autoatlas.ps1" -FromDirectory .\release-assets
```

### 2.3 退出码

| 码 | 含义 |
|---|---|
| `0` | 安装成功并已通过 `atlas.exe --version` 验证（`-SkipCli` 时不跑这项） |
| `1` | 下载 / 校验 / 解压 / 布局 / 安装 / 验证失败（已有安装被回滚，或从未被触碰） |
| `2` | 参数或用法错误（在联网、写文件之前返回） |

失败时脚本打印 `Install failed: ...` 并以非 0 退出。正常输出（`==> ...` 步骤、`OK  <zip>  (<bytes> bytes)`、`atlas 0.3.0`）直接打印到控制台；参数用法错误为红色提示。

## 3. 安装后布局

```
%LOCALAPPDATA%\AutoAtlas\
├─ bin\
│  ├─ atlas.exe            # AutoAtlas CLI
│  ├─ LICENSE.txt
│  ├─ README.txt
│  └─ ui\                  # 随 CLI zip 附带的 Studio 网页静态资源（index.html / style.css / app.js …）
├─ studio\
│  ├─ autoatlas-desktop.exe
│  ├─ WebView2Loader.dll
│  ├─ LICENSE.txt
│  ├─ README.txt
│  └─ ui\                  # 随 Studio zip 附带的同一套静态资源
└─ install.json            # 本脚本写的安装元数据（UTF-8，无 BOM）
```

- `bin\` 是 CLI zip 的全部内容；`studio\` 是 Studio zip 的全部内容。两个 zip 都把程序文件放在 zip 根（另有 `ui\` 子目录），所以 `ui\` 会落在 `bin\ui\`（CLI 包）与 `studio\ui\`（Studio 包）。
- `atlas studio .` 与桌面壳 `autoatlas-desktop.exe` 查找网页资源的顺序：`$env:AUTOATLAS_STUDIO_DIR` → `<项目>\studio` → 可执行文件同目录 `ui\` / `studio\` → 父目录 `ui\` / `studio\ui`（之后才是源码路径与 cwd 后备）。因此安装后的 `bin\ui\` / `studio\ui\` 会被优先使用，装好后**不需要源码仓库**即可离线运行。

`install.json` 字段（真实值，不伪造）：

| 字段 | 例 | 含义 |
|---|---|---|
| `schemaVersion` | `1` | 元数据格式版本 |
| `product` / `version` / `tag` / `channel` | `AutoAtlas` / `0.3.0` / `v0.3.0-preview` / `preview` | 产品、zip 名里的版本、请求的 tag、通道 |
| `installedAt` | `2027-01-01T17:43:58Z` | 本次安装完成的 UTC 时间 |
| `installDir` | `C:\...\AutoAtlas` | 安装根目录（绝对路径） |
| `source` | `github-release` 或 `directory` | 在线下载 / `-FromDirectory` |
| `path.state` | `added` / `already-present` / `skipped` / `error` | 本次对 User PATH 做了什么 |
| `path.binDir` | `C:\...\AutoAtlas\bin` | 加入 PATH 的目录（`-SkipCli` 时为 `null`） |
| `versionOutput` | `atlas 0.3.0` | 实际运行 `atlas.exe --version` 的输出（`-SkipCli` 时为 `null`） |
| `components.cli` / `components.studio` | `{asset, sha256, bytes, files[]}` | 每个组件的 zip 文件名、校验和、字节数、安装的文件（相对组件目录；包含 `ui/...`） |

## 4. PATH 策略

- 默认只改 **User** PATH：读取 `[Environment]::GetEnvironmentVariable('Path','User')`；若 `$InstallDir\bin` 尚未出现（大小写不敏感，忽略结尾 `\`、引号与 `%VARS%` 展开后比较），就追加到末尾并用 `[Environment]::SetEnvironmentVariable('Path', ..., 'User')` 写回。已有则不重复写。
- 不修改系统（Machine）PATH，不需要管理员。
- **`-NoPath` 完全不读不写 User PATH**；`-SkipCli` 也跳过 PATH。
- 已经打开的终端/进程不会自动刷新 PATH：请**开一个新终端**；或在当前会话临时 `$env:Path = "$env:LOCALAPPDATA\AutoAtlas\bin;$env:Path"`。
- 若写 PATH 失败（例如被策略限制），脚本给 warning、安装仍完成（exit 0）；按提示手动把 `bin` 加到用户 PATH，或直接用完整路径。
- 若 `-InstallDir` 含 `;`、`"` 等不能进 PATH 的字符且未加 `-NoPath`，脚本以 exit 2 拒绝——换目录或加 `-NoPath`。

## 5. 安装后自检

```powershell
atlas --version                                   # atlas 0.3.0
& "$env:LOCALAPPDATA\AutoAtlas\bin\atlas.exe" audit .    # 不依赖 PATH 的写法
Get-Content "$env:LOCALAPPDATA\AutoAtlas\install.json" -Raw | ConvertFrom-Json
Get-ChildItem "$env:LOCALAPPDATA\AutoAtlas\bin\ui" -Name | Select-Object -First 5
```

- `atlas.exe --version` 应输出 `atlas 0.3.0`，exit 0。
- `install.json` 的 `components.*.sha256` 应与 release 的 `SHA256SUMS.txt` / `manifest.json` 一致；`versionOutput` 是实际输出。
- `bin\ui\index.html`、`studio\ui\index.html` 存在即说明网页资源随包装好。

## 6. 手动 zip 安装（不用脚本）

1. 从 [Releases](https://github.com/APImonO/AutoAtlas-releases/releases/tag/v0.3.0-preview) 下载 `AutoAtlas-CLI-v0.3.0-windows-x64.zip`、`AutoAtlas-Studio-v0.3.0-windows-x64.zip`、`SHA256SUMS.txt` 到同一目录。若 GitHub 附件更新滞后，以分发仓库 `releases/v0.3.0/SHA256SUMS.txt` 为准。
2. 校验（与 `SHA256SUMS.txt` 对应行比较，十六进制大小写不敏感）：
   ```powershell
   cd $env:USERPROFILE\Downloads
   Get-Content .\SHA256SUMS.txt
   Get-FileHash .\AutoAtlas-CLI-v0.3.0-windows-x64.zip -Algorithm SHA256
   Get-FileHash .\AutoAtlas-Studio-v0.3.0-windows-x64.zip -Algorithm SHA256
   # 备选：certutil -hashfile .\AutoAtlas-CLI-v0.3.0-windows-x64.zip SHA256
   ```
   **不匹配就不要解压。**
3. 解压到推荐布局（zip 根即程序文件，另有 `ui\` 子目录；解到 `bin\` / `studio\` 即可保留 `ui\`）：
   ```powershell
   $dest = "$env:LOCALAPPDATA\AutoAtlas"
   Expand-Archive .\AutoAtlas-CLI-v0.3.0-windows-x64.zip -DestinationPath "$dest\bin" -Force
   Expand-Archive .\AutoAtlas-Studio-v0.3.0-windows-x64.zip -DestinationPath "$dest\studio" -Force
   & "$dest\bin\atlas.exe" --version
   ```
   手动解压不会生成 `install.json`（它由脚本写）。
4. 加入 PATH（二选一）：系统属性 → 环境变量 → 用户变量 `Path` 添加 `%LOCALAPPDATA%\AutoAtlas\bin`，然后开新终端；或不改 PATH，每次写完整路径 `& "$env:LOCALAPPDATA\AutoAtlas\bin\atlas.exe" audit .`。
5. 想保留脚本的校验/回滚/install.json 但完全离线：见 §7 `-FromDirectory`。

## 7. 离线安装与校验说明

- `-FromDirectory <dir>` 要求目录里有 `SHA256SUMS.txt` 与（所需的）两个 zip；脚本把文件**复制到临时目录后再校验/解压**；完全不访问网络。
- `SHA256SUMS.txt` 格式：每行 `<64 位十六进制 SHA-256><空白><文件名>`（可选 `*` 前缀，兼容 `sha256sum` 输出）；文件名只接受纯文件名（不含 `/`、`\`、`..`）。
- 脚本从 `SHA256SUMS.txt` 按名字模式挑选（每种必须**恰好一条**）：
  - CLI：`AutoAtlas-CLI-v<major>.<minor>.<patch>-windows-x64.zip`
  - Studio：`AutoAtlas-Studio-v<major>.<minor>.<patch>-windows-x64.zip`
  缺失 → 失败；多于一条 / 同名校验和冲突 / 行格式坏 → 失败。
- 所有本次要安装的 zip 都校验通过后，才开始解压；解压前还会拒绝含 `..` 或绝对路径条目的 zip。任一不匹配 → exit 1，**不创建/不改动安装目录**。
- 校验和来自同一个 release 的 `SHA256SUMS.txt`：能发现下载损坏/被替换，但不是签名，不能防御 release 账号本身被攻破；预览版 exe 未签名，SmartScreen 可能提示。
- 目录布局（自测用脚本）：
  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\test-install.ps1 -FromDirectory D:\Project\repository\AutoAtlas-releases\releases\v0.3.0
  ```
  该脚本**全部用 `-FromDirectory` + `-NoPath`**，不联网、不改 User PATH（仅比较运行前后的 User PATH 值）。覆盖：全新安装、zip 内全部文件（含 `ui\` 静态资源）保留、`bin\ui` / `studio\ui` 布局、`install.json`、幂等重装、篡改 zip、篡改/缺失校验和、缺 zip、`-SkipCli` / `-SkipStudio`、用法错误 exit 2、安装后验证失败回滚、安装后的 `bin\atlas.exe studio` 能启动并对外提供自带 UI（`/api/health` → `ok:true`，`assets:` 指向 `<InstallDir>\bin\ui`）、User PATH 未变、无暂存/备份残留。预期最后一行 `ALL PASS: 90 checks passed`（Windows PowerShell 5.1 + 2027-01-01 最终 `636a704` / 281-test zip 实测）。

## 8. 从源码构建

前置：Rust 工具链（`cargo`；Windows GNU 目标另需 MinGW 的 dlltool/gcc，见 README）。在仓库根：

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
cargo build --release                                    # → target\release\atlas.exe
cargo test                                               # 当前 main：281 tests（以本地实跑为准）
cargo build --release --manifest-path desktop/Cargo.toml # → desktop\target\release\autoatlas-desktop.exe（+ WebView2Loader.dll）
```

- 从源码运行时 `atlas studio` 使用仓库里的 `studio\` 资源；源码运行 / 开发见 [README「从源码运行 / 5 分钟快速开始」](../README.md)、[desktop/README.md](../desktop/README.md)、[studio/README.md](../studio/README.md)。
- 工具链、构建耗时等记录：[docs/DESKTOP_RELEASE.md](DESKTOP_RELEASE.md)。

## 9. 升级与卸载

**升级**：重跑同一个安装命令（或 `-Tag` 换 tag）。脚本会校验新包 → 解压到 staging → 把 `bin\`、`studio\` 整体换入 → 验证 `atlas --version`；旧目录在新版验证通过后删除。失败自动回滚旧目录。建议先关闭正在运行的 Atlas Studio / 桌面端；若旧文件被占用无法删除，脚本会保留 `.autoatlas-backup-*` 并 warning，关闭程序后可手动删该目录。
> 没有自动更新 / 版本检查；重跑安装脚本才会更新。每次成功安装都会更新 `install.json`。

**卸载**（脚本不提供 uninstall 命令）：
1. 关闭你的 Atlas Studio 浏览器服务 / `autoatlas-desktop.exe`；
2. 删除 `%LOCALAPPDATA%\AutoAtlas`（或你自定义的 `-InstallDir`）；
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
| `atlas studio .` / 桌面端报 `Atlas Studio assets not found` | 确认 `bin\ui\index.html`、`studio\ui\index.html` 存在（随包资源）。若你手动解压漏了 `ui\`，重新解压整个 zip；也可以用 `$env:AUTOATLAS_STUDIO_DIR = "<含 index.html 的目录>"` 显式指定。 |
| Studio 桌面窗口打不开 / 白屏 | 确认已装 Microsoft Edge **WebView2 Runtime**；`autoatlas-desktop.exe` 与 `WebView2Loader.dll` 在同一目录；用浏览器版 `atlas studio .` 对照。 |
| 启动桌面端后它检查的不是我的项目 | 桌面端第一个参数是项目根：`autoatlas-desktop.exe D:\path\to\project`，或设 `AUTOATLAS_PROJECT_ROOT`；未给时默认指向构建机的示例仓库（通常不存在）。 |
| 端口 4317 被占用 | `atlas studio . --port 4320`（或其它空闲端口），打开对应 URL。 |
| 下载失败 / 连不上 GitHub | 换网络或走离线：手动下载三个附件到同一目录，再 `install.ps1 -FromDirectory <dir>`。 |
| 装完后没有 `bin\ui` / `studio\ui`，或缺少 `auto-prompt` / `auto-rewrite` / `evidence` / `proof` 等命令，或 Studio 没有自动草稿区（`#auto-section`） | GitHub Release 附件可能滞后于分发仓库（拿到的是旧快照，如 226/267-test 包）。从分发仓库取最新的 `SHA256SUMS.txt` + 两个 zip，用 `-FromDirectory` 安装；或等维护者更新 release 附件。不要绕过 SHA-256 校验。 |
| `SHA256 mismatch` / `does not list ...` / `missing release asset` | 附件不完整或不是同一批：从同一 release 重新下载 `SHA256SUMS.txt` 与两个 zip。不要绕过校验。 |
| 重装时旧 exe 被占用 | 关闭正在运行的 `atlas studio` / `autoatlas-desktop.exe` 后重试。安装失败会回滚；残留 `.autoatlas-backup-*` 可在关闭后删除。 |
| 校验通过但 `--version` 不是预期 / 验证失败 | 脚本 exit 1 并回滚；核对 `-Tag` 与资产是否对应、`install.json.versionOutput`，把完整输出反馈给维护者。 |

## 11. 限制（诚实标注）

- Windows x64 **preview**：仅此平台有预编译包；行为与 CLI 契约可能变化。
- **未签名**：无 Authenticode 签名，SmartScreen 可能拦截；`SHA256SUMS.txt` 不是签名。
- **无自动更新 / 无 MSI/NSIS 安装包 / 无系统级安装 / 无单实例 / 无卸载程序**（卸载见 §9）。
- 默认在线下载路径已实测：从 GitHub Release `v0.3.0-preview` 下载 `SHA256SUMS.txt` + 两个 zip → 校验 → 解压 → 安装 → `atlas --version` 成功（2027-01-01，约 11s，`-NoPath`、临时目录）。**以 GitHub Release 实际附件为准**：若发布页附件滞后于分发仓库（例如缺少 `ui\`、`atlas proof` 或 Studio 的自动草稿区，或仍是 226/267-test 旧快照），拿到的就是旧包；请从分发仓库取最新 `SHA256SUMS.txt` + zip 用 `-FromDirectory` 安装，或等维护者更新附件。最终 `636a704` / 281-test 包已分别实测：在线默认安装 exit 0（约 10s，得到 CLI sha256 `2290f668…d590c` / Studio `a9946839…f28b0`，`bin\ui`、`studio\ui` 齐全，`atlas --help` 含 `proof` / `auto-prompt` / `auto-rewrite` / `evidence`）；离线 `-FromDirectory` 90 项通过。上传中途若 `SHA256SUMS.txt` 已更新而 zip 尚未传完，脚本会按预期 `SHA256 mismatch` exit 1、不解压、不留安装目录（实测过一次）。
- 离线 `-FromDirectory` 路径已用刷新后的 release zip（带 `ui\`）实跑 **90 项通过**（含 `bin\ui` / `studio\ui` 与安装后 Studio 启动）。
- 仅在本机 Windows PowerShell 5.1.26100 实测；脚本避开 PowerShell 7 专有语法，但本机没有 pwsh 7 可实跑。
- raw 安装脚本 URL 已生效：实测 `Invoke-WebRequest` 下载成功（23,856 B，sha256 `e80e942d…c5022`，与仓库脚本字节一致），并用该下载文件以 `-FromDirectory` 安装最终包 exit 0；在线安装（仓库内同一脚本）也在最终包上 exit 0（约 10s）。构建机对 `github.com` / `raw.githubusercontent.com` 的网络偶发抖动，未能把「raw 下载 → 在线安装」作为单条命令连续跑完；两者分别实测成功且脚本文节一致。
- 使用层面的 preview 限制（真实 LLM C3 未实现、auto-rewrite 需本地 agent 等）见 [USAGE.md](USAGE.md)；Studio 的完整功能与边界见 [studio/README.md](../studio/README.md)、[desktop/README.md](../desktop/README.md)。

## 12. 相关链接

- [README](../README.md) · [USAGE.md](USAGE.md) · [RESULTS_SUMMARY.md](RESULTS_SUMMARY.md) · [结构图](assets/autoatlas-architecture.svg)
- [GitHub Release v0.3.0-preview](https://github.com/APImonO/AutoAtlas-releases/releases/tag/v0.3.0-preview) · [AutoAtlas-releases](https://github.com/APImonO/AutoAtlas-releases)
- [docs/DESKTOP_RELEASE.md](DESKTOP_RELEASE.md) · [docs/AUTO_PROMPT.md](AUTO_PROMPT.md) · [docs/AUTO_REWRITE.md](AUTO_REWRITE.md) · [docs/ATLAS_LINK.md](ATLAS_LINK.md) · [docs/MCP_TOOLS.md](MCP_TOOLS.md) · [docs/EVIDENCE_CHAIN.md](EVIDENCE_CHAIN.md)
