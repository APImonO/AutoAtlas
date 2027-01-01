# AutoAtlas 自动更新（Windows x64 预览版）

> 相关：[安装与升级](INSTALL.md) · [上手指南](USAGE.md) · [更新脚本](../scripts/update.ps1) · [更新测试](../scripts/test-update.ps1) · [安装器](../scripts/install.ps1)

AutoAtlas 的更新分两层：

- **安装器 `scripts/install.ps1`**：真正下载/解压/替换文件的组件。它负责按 `SHA256SUMS.txt` 校验 zip、staging、交换目录、失败回滚，以及运行 `atlas.exe --version` 验证。
- **更新器 `scripts/update.ps1`**（本页）：只做“读安装元数据 → 读 release feed → 数值版本比较 → 有更高版本才以子进程调用安装器 → 安装成功后再做一致性复核并记账”。它不自己实现第二套解压/校验逻辑，也不会绕过安装器的校验。

**默认不开启自动更新**：安装器默认不登记计划任务，`update.ps1` 也不会自己悄悄安装任务。只有显式传入安装器的 `-AutoUpdate`（安装成功后由安装器调用 `update.ps1 -RegisterAutoUpdate`）或显式运行 `update.ps1 -RegisterAutoUpdate`，才会登记当前用户的每日计划任务；也可以只用 `update.ps1` 手动检查/手动更新。

## 它是什么、不是什么

| 是 | 不是 |
| --- | --- |
| 当前用户可运行的手动检查/手动更新脚本 | 不是管理员/系统级更新服务 |
| 显式 opt-in 的 Windows 计划任务（`update.ps1 -RegisterAutoUpdate` 或安装器 `-AutoUpdate`）：每日一次，登录时以当前用户运行 | 不是常驻后台进程、托盘程序或自动唤醒的守护服务 |
| 有更新才调用现有 `install.ps1`，沿用它的 SHA256 校验、staging、回滚、版本验证 | 不是第二套安装器，不跳过、不弱化、不重写校验 |
| 数值比较 `major.minor.patch`；同版本/更旧 feed 不做事，不降级 | 不是字符串比较；不比较 prerelease 优先级，不支持带 `-beta.1`/`+build` 的版本号 |
| 安装成功后写 `update-state.json`，真实失败写 `update.log` 且不写成功状态 | 不是“安装器说失败也报成功”；不是在失败时伪造 `lastUpdatedAt` |
| 完整 zip 更新（lite 只下 CLI zip，full 下 CLI + Studio zip） | 不是 delta/增量补丁，不是灰度发布，不是版本回退/多版本并存 |
| 仅 Windows x64 预览版 | 无 macOS/Linux 自动更新；无 MSI/MSIX/应用商店更新器 |
| 信任来源是 HTTPS + GitHub + 同源 `SHA256SUMS.txt` | **不是签名验证**；没有独立签名根、公钥、TUF/阈值签名或防回滚计数 |

## 适用范围与前提

- Windows x64 预览版；只用 Windows 自带能力（`Invoke-WebRequest`、`schtasks.exe`、.NET 类、内置 cmdlet），不调用 `gh`、`git`、`curl.exe`，不下载额外工具。
- 不需要管理员。脚本不请求提权，计划任务也是当前用户、仅登录时运行（`InteractiveToken`）。
- 需要先用官方 `scripts/install.ps1` 安装过（目录中有 `install.json`）。缺 `install.json` 时更新器以退出码 2 结束并提示先安装；它不会猜一个安装目录，也不会在空目录里“更新”。
- 脚本按 Windows PowerShell 5.1 兼容语法编写（`#requires -Version 5.1`），也避免依赖 PowerShell 7 专有语法；**本次实测只在 Windows PowerShell 5.1 上完成，PowerShell 7 未安装、未实测**（见“测试与证据”）。
- 默认安装目录：`$env:LOCALAPPDATA\AutoAtlas`；可用 `-InstallDir` 指向自定义目录。
- 默认 feed：`https://raw.githubusercontent.com/APImonO/AutoAtlas-releases/main/releases/latest.json`
- 默认 installer（未给 `-InstallerPath` 时）：`https://raw.githubusercontent.com/APImonO/AutoAtlas/main/scripts/install.ps1`，下载到本次运行的临时目录。

### feed 结构（真实发布 feed 的字段）

```json
{
  "schemaVersion": "1",
  "product": "AutoAtlas",
  "version": "0.3.0",
  "tag": "v0.3.0-preview",
  "channel": "preview",
  "notes": "releases/v0.3.0/RELEASE_NOTES.md",
  "artifacts": [
    { "id": "cli",    "file": "releases/v0.3.0/AutoAtlas-CLI-v0.3.0-windows-x64.zip",    "sha256": "…64 hex…", "bytes": 3461188 },
    { "id": "studio", "file": "releases/v0.3.0/AutoAtlas-Studio-v0.3.0-windows-x64.zip", "sha256": "…64 hex…", "bytes": 15303114 }
  ]
}
```

更新器会校验（feed 不合法即失败，不改安装）：

- `product == "AutoAtlas"`；`version` 是纯数值 `X.Y.Z`（无前导零、无 prerelease/build 后缀）；`tag` 符合安装器同样的安全 tag 规则（`[A-Za-z0-9][A-Za-z0-9._-]{0,63}`，不含 `..`）。
- `artifacts` 非空；每个条目有非空 `id`、`file`、64 位十六进制 `sha256`；若带 `bytes` 则必须是正整数。
- 当前模式所需的制品：**lite 必须有 `cli`；full 必须有 `cli` 和 `studio`**；同 id 不能重复。
- 制品文件名必须与版本一致：`AutoAtlas-CLI-v<version>-windows-x64.zip`（`studio` 为 `AutoAtlas-Studio-v<version>-windows-x64.zip`）。
- `channel`、`notes`、`bytes`、`publishedAt` 只用于显示/记录；`channel` 不参与选版（本更新器不切频道）。

> `install.ps1` 实际校验的是 release tag 目录下的 `SHA256SUMS.txt` 与 zip；feed 里的 `sha256` 由 `update.ps1` 在安装完成后比对复核。两者应当由同一条发布流程生成；详见“安全模型与边界”。

## 快速开始（手动）

在仓库根目录（或把脚本下载到本机后）用 `powershell.exe`：

```powershell
# 1) 只检查，不写任何文件（包括日志与状态）
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1 -CheckOnly

# 2) 指定自定义安装目录检查
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1 -CheckOnly -InstallDir C:\Tools\AutoAtlas

# 3) 手动更新（有更新才调用 install.ps1；更新后不修改 PATH）
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1

# 4) 计划任务/无人值守用法：安静模式，仍会写 <InstallDir>\update.log
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1 -Quiet
```

`-CheckOnly` 的输出示例（实际值随 feed 变化）：

```text
AutoAtlas update check (read-only)
  currentVersion  : 0.3.0
  latestVersion   : 0.4.0
  updateAvailable : true
  tag             : v0.4.0-preview
  channel         : preview
  mode            : lite
  notes           : releases/v0.4.0/RELEASE_NOTES.md
  action          : would run install.ps1 -Tag v0.4.0-preview -InstallDir "C:\Users\me\AppData\Local\AutoAtlas" -NoPath -Lite
  No files were written (check-only).
```

离线/本地源（测试或内网镜像可用；安装器仍强制 SHA256）：

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1 `
  -InstallDir C:\Temp\AutoAtlas `
  -FeedFile .\feed.json `
  -FromDirectory .\dist\releases\v0.4.0 `
  -InstallerPath .\scripts\install.ps1 `
  -CheckOnly
```

去掉 `-CheckOnly` 即执行本地源更新。`-FromDirectory` 目录需含该版本的 CLI/Studio zip 与 `SHA256SUMS.txt`（与 `install.ps1 -FromDirectory` 的要求相同）；`-InstallerPath` 适合测试或锁定本仓库的安装器，默认则从 main 分支下载当前 `install.ps1`。

更新成功后再运行一次同样的命令会得到 “already up to date”，不会重复安装；如果 feed 比已装版本旧，同样不动作并提示不降级。需要修复/重装同版本时，请手动再次运行 `install.ps1`（本更新器不提供 `-Force`）。

## 参数

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `-InstallDir <dir>` | `$env:LOCALAPPDATA\AutoAtlas` | 已安装目录；读其中的 `install.json`，把日志/状态写在这里。更新时传给安装器同一个目录。 |
| `-FeedUrl <url>` | AutoAtlas-releases 的 `releases/latest.json` raw 地址 | 必须是 `https://`，且不得带 `userinfo`；非 https 在联网前以退出码 2 拒绝。被 `-FeedFile` 覆盖。 |
| `-FeedFile <path>` | 无 | 本地 feed JSON；优先于 `-FeedUrl`，用于离线/测试；本地源仅在你信任该文件时使用。 |
| `-FromDirectory <dir>` | 无 | 传给 `install.ps1 -FromDirectory`：从本地 release 目录读取 zip 与 `SHA256SUMS.txt`，不下载制品。 |
| `-InstallerPath <path>` | 下载 main 分支 `scripts/install.ps1` 到临时目录 | 指定本地 `install.ps1`（测试用当前仓库的脚本）。 |
| `-CheckOnly` | 关 | 只读检查：打印结果并退出 0；**不写任何文件**（不写日志/状态/安装文件，不建临时文件；远程 feed 读入内存）。不可与注册/取消同用。 |
| `-Quiet` | 关 | 抑制信息性控制台输出；错误仍写到 stderr。真正的运行（非 CheckOnly）仍追加 `update.log`，即使结果是 up-to-date。 |
| `-NoPath` | 关 | 为显式表达意图/自动任务命令行保留。**更新器始终向安装器传 `-NoPath`，自身从不改 PATH**；即使不加此开关，PATH 也不会被更新器改动。 |
| `-RegisterAutoUpdate` | 关 | 显式登记每日自动更新：复制 `update.ps1` 到安装目录并创建计划任务；**不会立刻拉 feed 或更新**；需要已有 `install.json`。安装器的 `-AutoUpdate` 也通过调用本路径登记（见“安装时登记”）。 |
| `-UnregisterAutoUpdate` | 关 | 删除由 `-TaskName` 指定的计划任务（不存在不算错），状态文件存在时把 `autoupdate.registered` 记为 `false`；不要求 `install.json`。 |
| `-TaskName <name>` | `AutoAtlas Auto Update` | 计划任务名（注册/取消都用）；不能含 `" < > | ? *` 或控制字符，最多 200 字符。测试务必用唯一名并清理。 |
| `-TaskTime <HH:mm>` | `09:00` | 每日本地时间（24 小时制，如 `9:05` 会规范成 `09:05`）。只用于注册；非法值退出 2。 |

`-RegisterAutoUpdate` 与 `-UnregisterAutoUpdate` 互斥，二者都不能与 `-CheckOnly` 组合（退出 2）。

### 退出码

| 退出码 | 含义 |
| --- | --- |
| `0` | 已是最新（feed ≤ 已装版本）；`-CheckOnly` 成功（无论是否有更新）；更新成功并通过安装后复核；注册或取消成功（含任务本就不存在）。 |
| `1` | feed 下载/读取失败、feed JSON/结构校验失败、安装器退出非 0、安装后一致性复核失败、状态文件写入失败（安装器已完成后）、`schtasks` 注册/删除失败等。此时查看 stderr 与 `update.log`。 |
| `2` | 用法/参数错误（互斥开关、非法 TaskTime/TaskName、非 https FeedUrl、`-FromDirectory`/`-InstallerPath` 不存在）、`install.json` 缺失或无法解析、`installMode` 非法。 |

## 状态机与更新流程

```text
参数/路径校验（错误 -> exit 2，无写入）
        │
        ├─ -RegisterAutoUpdate ──> 复制 update.ps1 -> schtasks /Create -> /Query 复核
        │                             └─ 成功: 合并写 update-state.autoupdate -> exit 0
        │                             └─ 失败: 尝试删除刚建任务 -> 日志 register-failed -> exit 1
        ├─ -UnregisterAutoUpdate ─> /Query -> 存在则 /Delete /F -> 再 /Query 复核
        │                             └─ 状态存在: registered=false, unregisteredAt -> exit 0/1
        └─ 检查/更新流程
             读 install.json（缺失/非法 -> exit 2；不写日志）
             读 feed + 校验 + 选择模式对应制品（失败 -> exit 1；安装不变）
             数值比较 feed.version 与 install.version
                ├─ feed.version <= install.version
                │      └─ "already up to date"（或提示不降级）
                │         仅追加 update.log；不改安装、不写 update-state → exit 0
                ├─ feed.version > install.version 且 -CheckOnly
                │      └─ 打印 current/latest/tag/channel/notes/mode/action → exit 0（零写入）
                └─ feed.version > install.version 且非 CheckOnly
                       子进程运行 install.ps1：
                         -Tag <feed.tag> -InstallDir <dir> -NoPath
                         [lite 时加 -Lite] [有 -FromDirectory 时加 -FromDirectory <dir>]
                         ├─ installer exit != 0
                         │     └─ 安装器的 staging/回滚负责保护安装
                         │         update.ps1 记录 installer-exit/result=failed → exit 1
                         │         update-state.json 不写成功（保持原样/不存在）
                         └─ installer exit == 0
                               └─ 复核 install.json：version、tag、installMode、所选组件 sha256
                                 以及 bin\atlas.exe（full 还有 studio\autoatlas-desktop.exe）存在
                                    ├─ 不一致 → 记录 failed → exit 1（不写成功状态；见限制）
                                    └─ 一致 → 原子写 update-state.json → 记录 result=updated → exit 0
```

模式解析：

1. `install.json` 有 `installMode` 且为 `full`/`lite` → 直接使用；
2. 没有该字段（旧安装）→ `studio\autoatlas-desktop.exe` 存在则 `full`，否则 `lite`；
3. `installMode` 是其它值 → 退出 2（不猜）。
4. 更新不会切换模式：`lite` 给安装器加 `-Lite`，`full` 不加。`full` 若缺 `studio` 制品会在 feed 校验阶段失败；`lite` 只要求 `cli` 制品。若要 full→lite 切换，请手动运行 `install.ps1 -Lite`；之后 `update.ps1` 会按新的 `install.json` 工作。

调用安装器的参数（子进程使用系统 `WindowsPowerShell\v1.0\powershell.exe -NoProfile -ExecutionPolicy Bypass -File ...`，避免 `exit` 结束更新器自身导致漏写状态）：

```text
-Tag <feed.tag> -InstallDir "<InstallDir>" -NoPath [-Lite] [-FromDirectory "<FromDirectory>"]
```

安装器自己会：读取该 tag 的 `SHA256SUMS.txt`（在线）或 `-FromDirectory` 里的 sums → 下载/复制选中的 zip → 逐字节 SHA256 校验 → 安全检查 zip 条目 → 解压到 `InstallDir\.autoatlas-staging-*` → 备份并交换 `bin\`（full 还有 `studio\`）→ 运行 `atlas.exe --version` 确认出现该版本号 → 成功后清理旧备份；交换/验证失败则恢复旧目录并退出 1；`update.ps1` 只是观察其退出码。

版本比较规则：

- 仅接受 `major.minor.patch` 三段非负整数（每段最多 9 位、不允许前导零）；比较按整数逐段进行，例如 `9.10.0 > 9.9.9`、`10.0.0 > 9.9.9`。
- 带 prerelease/构建元数据（如 `0.4.0-beta.1`、`0.4.0+abc`）不被支持：feed 里出现会退出 1 并说明原因，而不是截断后误比较。当前发布 feed 使用纯数字 `version`，tag 才是 `v0.3.0-preview` 形式。
- 只有 feed 严格大于已装版本才更新；相等/更旧不写任何安装文件或状态（仅日志追加）。没有 `-Force`，不会重装同版本。

## 文件、状态与日志

| 文件 | 何时 | 内容/说明 |
| --- | --- | --- |
| `<InstallDir>\install.json` | 只读 | 安装器写的元数据：`version`、`tag`、`installMode`、`components.{cli,studio}.sha256` 等。更新器在安装前后都读它。 |
| `<InstallDir>\update-state.json` | 更新成功、注册、取消时 | 见下方示例；更新成功时原子写入（同目录临时文件后替换）。up-to-date **不重写**；失败不写成功状态；若从未有状态，单独取消任务不会凭空创建它。 |
| `<InstallDir>\update.log` | 每次非 `-CheckOnly` 且 `install.json` 合法的运行 | UTF-8 追加；每行 `UTC 时间 [INFO|ERROR] key=value…`。记录 run、feed/up-to-date、installer-exit、result=updated/failed、注册/取消结果、错误。`-Quiet` 也写。不含 feed 查询参数/凭据；本地路径会记录。日志写不进去时只警告，不阻断更新。 |
| `<InstallDir>\update.ps1` | 仅 `-RegisterAutoUpdate`（直接运行，或由安装器显式 `-AutoUpdate` 调用） | 从当前运行的脚本（或 main 分支 raw 地址回退下载）复制，供计划任务运行；先临时文件再替换。安装器未传 `-AutoUpdate` 时不会查找/下载/执行任何 update 脚本，也不会创建此文件。 |
| `%TEMP%\autoatlas-update-*` | 非 CheckOnly 运行/注册期间 | 临时 feed/installer 下载、schtasks 输出重定向；`finally` 中清理。`-CheckOnly` 不创建。 |

`update-state.json` 示例（值仅为示意）：

```json
{
  "schemaVersion": 1,
  "lastCheckedAt": "2027-01-01T03:04:05Z",
  "lastUpdatedAt": "2027-01-01T03:04:05Z",
  "fromVersion": "0.3.0",
  "toVersion": "0.4.0",
  "tag": "v0.4.0-preview",
  "result": "updated",
  "installerExit": 0,
  "installMode": "lite",
  "source": "github-release",
  "autoupdate": {
    "registered": true,
    "taskName": "AutoAtlas Auto Update",
    "taskTime": "09:00",
    "schedule": "DAILY",
    "logon": "current user, interactive only",
    "script": "C:\\Users\\me\\AppData\\Local\\AutoAtlas\\update.ps1",
    "action": "powershell.exe -NoProfile -ExecutionPolicy Bypass -File \"C:\\Users\\me\\AppData\\Local\\AutoAtlas\\update.ps1\" -InstallDir \"C:\\Users\\me\\AppData\\Local\\AutoAtlas\" -Quiet -NoPath",
    "registeredAt": "2027-01-01T03:10:00Z"
  }
}
```

- 更新成功：`result=updated`、`lastCheckedAt`/`lastUpdatedAt`（真实 UTC）、`fromVersion`、`toVersion`、`tag`、`installerExit=0`、`installMode`、`source`（`directory` 或 `github-release`）被写入；若之前有 `autoupdate`，保留它。
- 注册：保留之前的更新字段，只新增/替换 `autoupdate`（`registered=true`、`taskName`、`taskTime`、`schedule=DAILY`、`logon`、`script`、`action`、`registeredAt`）。
- 取消：若状态存在且有 `autoupdate`，置 `registered=false` 并加 `unregisteredAt`，其它字段保留。
- 失败：不改写已有 `update-state.json`（没有则仍没有）；只在 `update.log` 写 `result=failed` 及 `stage`（如 `feed`/`feed-validation`/`installer`/`post-update-verification`/`state-write`）。安装器失败时日志还包含 `installer-exit installerExit=<code>` 与实际输出尾部摘要（最多 3 行，供排查）。
- `-CheckOnly` 完全不写这些文件。up-to-date 除日志外不改任何文件（安装目录逐文件快照仅多出 `update.log`）。

## 每日自动更新（显式 opt-in）

### 安装时登记：安装器 `-AutoUpdate`（显式、默认关）

安装器 `scripts/install.ps1` 已支持 `-AutoUpdate`。默认不登记；显式传入时，只有在安装已经成功并写好 `install.json` 后，才调用 `update.ps1 -RegisterAutoUpdate` 登记当前用户的每日任务。

```powershell
# 安装（lite 或默认 full）并在安装成功后登记每日自动更新
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install.ps1 -Lite -AutoUpdate
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install.ps1 -AutoUpdate -TaskName "AutoAtlas Auto Update" -TaskTime 09:00 -NoPath

# 注销（需要与注册时相同的任务名/安装目录；默认值如下）
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -UnregisterAutoUpdate
```

- `-AutoUpdate` **默认关**；不带该开关时不会查找、下载或执行任何 `update.ps1`，不会创建 `update.ps1`、`update-state.json` 或 `update.log`，也不会创建/改动计划任务（同目录即使有 update 脚本也不会执行）。
- 只有安装验证成功、`install.json` 已写入之后，安装器才以 Windows PowerShell 子进程调用 `update.ps1 -RegisterAutoUpdate -InstallDir <InstallDir> -TaskName <TaskName> -TaskTime <TaskTime>`。默认任务名 `AutoAtlas Auto Update`、默认时间 `09:00`；`-TaskName`/`-TaskTime` 可传（未带 `-AutoUpdate` 时被忽略；非法值只会使注册失败，安装仍成功）。
- 只登记任务：不会拉 feed、不会立即更新；注册仍由 `update.ps1` 完成，同样的 `update-state.json.autoupdate` 与 `update.ps1` 副本规则适用。
- **注册失败仅 warning**：任务名/时间非法、schtasks 权限不足、脚本下载失败等，安装器打印 `installation succeeded, but auto-update was NOT registered: ...` 与手动重试命令；**不回滚已安装文件，安装器仍退出 0**。
- `-SkipCli`（未安装 CLI）或 `install.json` 未能写入时，带 `-AutoUpdate` 也只 warning 跳过注册，安装本身仍成功。
- `-Lite -AutoUpdate` 受支持（保持 lite 布局，只有 CLI）；默认 full + `-AutoUpdate` 同样受支持。
- `update.ps1` 优先取与 `install.ps1` 同目录的脚本；若不存在（例如由临时下载的 `install-autoatlas.ps1` 运行），从 main 分支 raw 下载 `scripts/update.ps1` 到临时文件后调用，并在结束后清理临时文件。
- 集成测试属安装器套件：`scripts/test-install.ps1`（install-ux：**152→218 checks**）覆盖无 flag 不触碰 update 文件（含诱饵 update.ps1 不执行）、`-Lite -AutoUpdate`、full + `-AutoUpdate`、`-TaskName`/`-TaskTime` 透传、注册失败 warning 仍 exit 0、安装失败不登记、唯一临时任务名清理等。`scripts/test-update.ps1` 的 **133 checks** 仅测更新器本身，不含此安装器集成路径。

### 手动注册：`update.ps1 -RegisterAutoUpdate`

```powershell
# 默认安装目录、默认任务名 "AutoAtlas Auto Update"、默认每天 09:00
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1 -RegisterAutoUpdate

# 自定义安装目录/时间/任务名
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1 -RegisterAutoUpdate `
  -InstallDir C:\Tools\AutoAtlas -TaskName "AutoAtlas Auto Update" -TaskTime 09:00
```

- 必须有已有 `install.json`；没有则退出 2，不创建任务、不下载脚本。
- 不会在注册时检查 feed 或执行更新；只是登记“每天这个时间运行更新器”。
- 复制当前 `update.ps1` 到 `<InstallDir>\update.ps1`（若当前脚本就是该文件则不重复复制；若从临时脚本运行且没有本机源文件，可从 main 分支 raw 的 `scripts/update.ps1` 回退下载，再复制）。每次注册会覆盖目标 `update.ps1` 为当前版本。
- 用 `schtasks.exe /Create /SC DAILY /ST <HH:mm> /F` 创建**当前用户**的每日任务；同名任务会被 `/F` 覆盖。不传 `/RU`/`/RP`，不保存密码、不请求管理员、不设置最高权限。
- 注册后运行 `/Query` 复核；状态写入成功后输出成功；任何一步失败会尝试删除刚创建的任务并退出 1（避免留下未记账的孤儿任务）。注意：若同名旧任务被 `/F` 覆盖后在失败分支被清理，旧任务不会恢复。
- 成功后 `update-state.json.autoupdate` 记录任务名、时间、计划、脚本路径、实际动作。

实际创建的任务（已由测试的 `schtasks /Query /XML` 验证）：

```text
任务名   : <TaskName>（默认 AutoAtlas Auto Update）
程序     : powershell.exe
参数     : -NoProfile -ExecutionPolicy Bypass -File "<InstallDir>\update.ps1" -InstallDir "<InstallDir>" -Quiet -NoPath
触发器   : 每天本地 <TaskTime>（StartBoundary 带当天日期、DaysInterval=1）
账户     : 当前用户；LogonType = InteractiveToken（仅在该用户登录时运行）
```

- 计划任务运行的是 `-Quiet -NoPath` 的更新器：**只读检查并有更新时自动安装**，即“自动更新”本身；不是只弹提醒。运行输出被抑制，结果看 `update.log` / `update-state.json`。
- 不会在关机/未登录时运行；未设置唤醒或补跑，错过的计划时刻不保证自动补偿（可在任务计划程序中手动运行，或再跑一次 `update.ps1`）。没有托盘提示/系统通知/更新弹窗。
- 路径中含空格时 `/TR` 使用引号（已用含空格的临时根目录实测通过）；过长的 `InstallDir` 可能使 `schtasks` 命令行超限而注册失败，脚本会显示 schtasks 的错误并清理，请改用较短安装路径或手动运行更新器。
- 任务默认以当前用户的普通权限运行；安装目录在用户目录下（默认 `%LOCALAPPDATA%`）因此不需要管理员。

查看/确认：

```powershell
schtasks /Query /TN "AutoAtlas Auto Update" /FO LIST /V
schtasks /Query /TN "AutoAtlas Auto Update" /XML
Get-Content "$env:LOCALAPPDATA\AutoAtlas\update.log" -Tail 20
Get-Content "$env:LOCALAPPDATA\AutoAtlas\update-state.json" -Raw
```

### 取消

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1 -UnregisterAutoUpdate
# 自定义名/目录也接受：-TaskName ... -InstallDir ...
```

- 任务存在则 `schtasks /Delete /F` 删除并再次 `/Query` 确认；不存在也成功退出 0（幂等）。
- 状态文件存在时只把 `autoupdate.registered` 置 `false` 并记录 `unregisteredAt`，不会删除日志或更新记录。
- 取消不会卸载已安装的 AutoAtlas，也不会删除 `update.ps1`；之后仍可手动运行它检查/更新。

> **安装器 `-AutoUpdate` 已实现（显式、默认关）**：安装成功后，安装器会用 `update.ps1 -RegisterAutoUpdate -InstallDir <dir> -TaskName <name> -TaskTime <HH:mm>` 登记当前用户每日任务（`-TaskName`/`-TaskTime` 可传，默认 `AutoAtlas Auto Update` / `09:00`）；注册失败仅是 warning、不回滚、安装器仍退出 0；不带 `-AutoUpdate` 时完全不触碰 update 文件；`-Lite -AutoUpdate` 支持。也可以不使用安装器开关，直接运行上面的 `update.ps1 -RegisterAutoUpdate`。详见上文“安装时登记”与文末“安装器 `-AutoUpdate` 已实现”。

## 安全模型与边界

### 信任根：同源校验，不是签名

- 更新器从 HTTPS 的 GitHub raw 读取 feed；安装器从 HTTPS 的 GitHub Releases 下载 `SHA256SUMS.txt` 与 zip；默认的 `install.ps1` 也从 HTTPS 的 GitHub raw main 获取。这些内容都来自 GitHub 仓库/发布，属于**同一信任源**。
- `SHA256SUMS.txt` 只证明“zip 字节与同一 release 里列出的哈希一致”，可发现下载损坏、错误镜像、被替换但未同步改 sums 的 zip。**它不是数字签名**：没有独立密钥、没有嵌入脚本的公钥、没有 minisign/Ed25519 验签、没有 TUF 根轮换或阈值。
- 因此：若 GitHub 账号/组织、`AutoAtlas-releases` 发布内容、或 `AutoAtlas` 的 main 分支被攻破，攻击者可以同时替换 feed、sums、zip（以及默认下载的 `install.ps1` 本身），此更新器无法识别。HTTPS 只保护传输链路；本地代理/企业中间证书等仍取决于系统信任库。
- 同样，二进制未签名（安装器文档已说明）；SmartScreen/杀软行为未测试。不要把它当作已做代码签名或供应链完整性验证。

### feed 与发布的一致性

- 更新器从 feed 取 `version`/`tag`，并要求 feed 制品名称与版本一致；安装器则按 tag 从 GitHub 下载 `SHA256SUMS.txt` 与 zip 并 SHA256 校验。安装成功后，更新器再读取新的 `install.json`，核对 `version == feed.version`、`tag == feed.tag`、`installMode`、`components.{cli,studio}.sha256 == feed.artifacts…sha256`，且所需 exe 存在。
- **限制**：feed 声明与 release 的 `SHA256SUMS.txt` 若不一致，安装器只对 sums 负责（它通过 zip 名与 `--version` 检查版本）。安装器退出 0 后更新器复核会发现 feed sha 不一致并报失败、不写成功状态；但此时安装目录可能已被安装器换成“通过 sums 校验的另一个 zip”，更新器**不会自动回滚到旧版本**。这需要发布流程保证 feed 与 sums 同步；若出现，请查看 `update.log` 并重新用可信 release 运行 `install.ps1`。
- 同理：安装器成功之后若 `install.json` 复核失败（版本/tag/mode/组件 sha 非预期）或状态写入失败，退出码为 1，但安装可能已经是新文件；更新器只能诚实报错、不写成功状态，回滚能力仅限安装器自己在交换/验证阶段内的回滚。
- 无防回滚计数/最低版本/时间戳新鲜度检查：只做“相对当前已装版本是否更大”。控制 feed 的攻击者（在无签名模型下）可以发布任意更高版本；也可以让 feed 暂时返回旧版来阻止更新（不会自动降级安装）。feed 的 `publishedAt` 未用于安全判断。

### 运行边界

- 无降级、无同版本重装、无 `-Force`。需要修复安装请手动运行 `install.ps1`。
- 更新器自身不改 PATH，且无论是否传 `-NoPath` 都向安装器传 `-NoPath`。因此更新后不会新增/修复 PATH；若最初安装时未把 `bin` 加入 PATH，请继续用完整路径或手动把 `bin` 加入 PATH。
- 无管理员、无服务/后台守护、无开机自启；只有显式注册的当前用户每日任务，`InteractiveToken`，用户登录时才运行。无自动唤醒、无错过后保证补跑、无通知 UI。
- 更新器**不会终止任何进程**。若更新时 `atlas.exe`/Studio/使用安装目录的进程仍在运行，安装器的目录交换或备份清理可能失败：安装器设计为捕获交换/版本验证失败并尝试回滚；旧备份清理失败只警告并可能留下 `.autoatlas-backup-*` 目录。建议先关闭 AutoAtlas Studio/CLI 再更新。**本次测试未实测“运行中 exe 锁定”场景**；这是基于安装器既有实现与文档的限制说明。
- 没有跨进程互斥锁/更新锁：不要同时手动运行更新与计划任务，或同时跑两个更新器；安装器也没有全局锁。并发可能造成不可预测的目录交换冲突。
- 仅 Windows x64；无 macOS/Linux 更新器。无 delta 差分、无断点续传、无灰度发布/百分比/分频道选版、无多版本并存或回滚版本选择（`fromVersion`/`toVersion` 只记账）。旧版本 zip 由安装器在成功后清理；更新器不保留旧版备份。
- 本地 `-FeedFile`、`-FromDirectory`、`-InstallerPath` 是显式信任的本地输入（测试/离线/自制镜像）；不要指向不信任的目录/feed/脚本。`-FeedFile` 可以驱动 tag 选择（feed.tag 传给安装器），本地 feed 仍受 tag/制品名/sha 结构校验与安装后复核约束，但本地 feed 本身不是可信来源证明。
- `-TaskName` 同名任务会被 `/F` 覆盖；测试必须用唯一名并在 finally 中清理。状态/日志/安装目录不是防篡改存储；任何能以当前用户写安装目录的进程都可以改它们。更新器不是权限边界。

## 故障排查

| 现象 | 可能原因与处理 |
| --- | --- |
| `install.json not found ...`，退出 2 | `-InstallDir` 不是官方安装器安装的目录（或默认目录尚无安装）。先用 `scripts/install.ps1` 安装，或传入正确 `-InstallDir`。不会在空目录创建日志/状态。 |
| 退出 1，`download failed: ...` / `feed is not valid JSON` | 网络不可用、代理/证书问题、feed 地址错误或返回非 JSON（例如 GitHub 错误页）。检查 `-FeedUrl`/网络，或改用可信本地 `-FeedFile`。安装未被改动。 |
| 退出 1，`feed artifact ... does not match expected` / `feed does not list a 'cli' artifact` | feed 的 `version` 与制品文件名/缺项不一致，或 full 缺 `studio`。修复 feed/发布，不要绕过。 |
| 退出 1，安装器输出 `SHA256 mismatch for ...` | zip 字节与 `SHA256SUMS.txt` 不一致（下载损坏/被篡改/错配）。安装器在解压前中止，安装不变。重新获取可信 release 或检查 `-FromDirectory`；不要手改 sums 来“通过”。 |
| 退出 1，`installation failed; changes were rolled back: ...` | 安装器交换/验证失败并已尝试回滚，常见于 `atlas.exe`/桌面应用仍在运行、文件被占用或权限不足。关闭所有 AutoAtlas 进程后重跑；若残留 `.autoatlas-backup-*`，关闭进程后可手动清理。 |
| 退出 1，`post-update verification failed: ...` | 安装器退出 0 但 `install.json` 的版本/tag/mode/组件 sha 与 feed 不一致。安装可能已经变化；查看 `update.log`，核对 feed 与 release 的 `SHA256SUMS.txt`/`install.json`，必要时用可信安装器重装。 |
| 更新看似成功但 `update-state.json` 没变 | 确认退出码/日志。只有安装器退出 0 且安装后复核通过才写状态；`-CheckOnly` 与 up-to-date 不写状态。若状态写入失败，更新器退出 1 并在日志中写明（安装器可能已完成）。 |
| `-Quiet` 看不到任何输出 | 按设计安静模式只写 `update.log`；查看 `<InstallDir>\update.log`（UTC 时间）与 `update-state.json`。错误仍应在 stderr 出现。 |
| 注册失败 | 查看 stderr 的 `schtasks /Create failed ...`。确认 `schtasks.exe` 可用、任务名合法、非受限制会话、`InstallDir` 不要太长。脚本会在失败时清理刚建的同名新任务并记 `result=register-failed`。 |
| 计划任务不运行 | 该任务只在当前用户登录时运行（`InteractiveToken`），且未设置补跑/唤醒；检查 `schtasks /Query /TN ... /FO LIST /V` 的状态/上次运行结果、`update.log`。可手动运行 `update.ps1 -Quiet` 或任务计划程序“运行”。 |
| 旧安装被识别成错误模式 | `install.json` 无 `installMode` 时按是否存在 `studio\autoatlas-desktop.exe` 推断。如果曾手动删/留 `studio` 目录导致不一致，请用 `install.ps1` 按正确模式重装（`-Lite` 或 full）以写入 `installMode`；更新器只读取不修改该字段。 |
| `installMode` 非法导致退出 2 | `install.json` 被改坏；重新用安装器安装，或修正为 `full`/`lite`。 |

调试提示：

```powershell
# 看完整控制台输出（不要 -Quiet）
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update.ps1 -CheckOnly
# 看最近日志
Get-Content "$env:LOCALAPPDATA\AutoAtlas\update.log" -Tail 30
# 核对安装元数据与状态
Get-Content "$env:LOCALAPPDATA\AutoAtlas\install.json" -Raw
Get-Content "$env:LOCALAPPDATA\AutoAtlas\update-state.json" -Raw -ErrorAction SilentlyContinue
```

## 测试与证据

### 如何运行

```powershell
# 默认从 ..\AutoAtlas-releases\releases\v0.3.0（或 -ReleaseDir / AUTOATLAS_RELEASE_DIR）取真实基线 zips
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\test-update.ps1

# 可选：保留/指定临时目录
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\test-update.ps1 -KeepTemp -TempRoot D:\Temp\auu-root
```

测试完全离线（只读本地 feed 与 dist；不请求网络），需要：

- 本仓库当前 `scripts/update.ps1`、`scripts/install.ps1`；
- 真实基线 release 目录（默认查找同级的 `AutoAtlas-releases\releases\v0.3.0`，或 `v0.3.0-preview`，或 `-ReleaseDir`），含真实的 `AutoAtlas-CLI-v0.3.0-windows-x64.zip`、`AutoAtlas-Studio-v0.3.0-windows-x64.zip`、`SHA256SUMS.txt`；
- .NET Framework 自带的 `csc.exe`（用于编译**仅测试用**的小桩 exe，见下）。不下载任何东西。

### 本次实际结果

运行环境：Windows PowerShell **5.1.26100.10248**，当前用户 `LAPTOP-53GLDQRT\ASUS`，**非提权**（`IsInRole(Administrator) = False`），Windows x64 预览版。

命令与结果（2027-01-01，本机）：

```text
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\test-update.ps1

AutoAtlas updater tests: total=133 passed=133 failed=0
Task Scheduler exercised: yes (unique name, removed)
EXIT=0 elapsed=25.8s
```

另用**含空格的临时根目录**（`%TEMP%\auu root`，测试的 `-TempRoot`）完整复跑：同样 `total=133 passed=133 failed=0`，EXIT=0，约 26.1 秒；任务 `/TR` 对带空格路径的引号处理通过，测试后该临时根目录下无残留，空根目录已删除。

测试后核对：`%LOCALAPPDATA%\AutoAtlas` 不存在且未被创建（测试期间子进程 `LOCALAPPDATA` 指向临时目录）；User PATH 长度/内容与测试前完全一致；`Get-ScheduledTask` 中没有任何 `AutoAtlas Update*` 任务；`%TEMP%` 无 `auu-*` 残留。4317/4318 上的开发服务不属于测试安装，未被触碰或终止（更新测试只在临时安装副本上运行）。

> 测试范围说明：以上 **133 checks 是 `scripts/test-update.ps1`（更新器自身）** 的数字，未因安装器 `-AutoUpdate` 集成而改动。安装器 `-AutoUpdate` 的集成路径由 install-ux 的 `scripts/test-install.ps1` 覆盖（安装器测试 **152→218 checks**，含无 flag 不触碰 update 文件、`-Lite -AutoUpdate`、full + `-AutoUpdate`、失败仅 warning 仍 exit 0、临时任务清理等）；本文档本次同步未修改代码/测试，也未重跑该安装器套件；同步后复跑 `scripts/test-update.ps1`（使用当前已接入 `-AutoUpdate` 的安装器）仍为 **133/133**，EXIT 0，约 26.1 秒。`test-update.ps1` 对安装器的调用均不传 `-AutoUpdate`（默认关），因此不会触发安装器侧登记。

### 覆盖内容（133 项断言，全部通过）

- **真实基线安装**：用当前 `install.ps1 -FromDirectory <真实 v0.3.0 release> -NoPath` 在临时目录安装 lite（`-Lite`，无 `studio`）与 full（有 `studio`），校验 `install.json` 版本/`installMode`。**旧安装兼容**：复制安装后删除 `installMode` 的 `install.json` 副本 → 无 studio exe 推断 `lite`，有 studio exe 推断 `full`（action 不带 `-Lite`）；legacy lite 还实际跑通到 9.9.9 且保持 lite。
- **up-to-date no-op**：feed 版本=已装 0.3.0 → `-Quiet` 退出 0 且无输出；`install.json`、`bin\atlas.exe` 哈希不变；无 `update-state.json`；安装目录逐文件快照仅多出 `update.log`；日志含 UTC 时间戳与 `result=up-to-date`。
- **有更新时 `-CheckOnly` 不写**：打印 current/latest/updateAvailable/tag/channel/mode/notes/action；action 含 `install.ps1 -Tag … -InstallDir … -NoPath -Lite -FromDirectory …`；安装目录（含已有 `update.log`）逐文件快照完全不变，无状态文件。
- **真实更新成功（lite）**：feed 9.9.9 + 合成 dist（CLI/Studio zip 由 csc 编译的桩 `atlas.exe` 构成，仅打印 `AutoAtlas 9.9.9`，用于让真实安装器的 `--version` 检查通过）→ 真实 `install.ps1` 校验/解压/交换/验证成功；`install.json` 版本/tag/mode/组件 sha 更新；无 `studio`；`bin\atlas.exe --version` 输出 `AutoAtlas 9.9.9`；`update-state.json` 全字段（真实 UTC 时间、from/to、tag、result=updated、installerExit=0、installMode、source）；日志记录；无 staging/backup/tmp 残留。
- **更新后再次运行**：同 feed `-Quiet` 退出 0、无输出、安装与 `update-state.json` 哈希不变（不重写状态），日志 `result=up-to-date`。
- **数值版本**：9.9.9 已装时，feed 9.10.0 → `updateAvailable: true`（证明不是字符串比较）；feed 9.9.8 → false/action none，真实运行提示不降级且安装/状态不变。
- **坏 feed 失败关闭**：畸形 JSON、短版本 `9.9`、prerelease `9.9.10-beta.1`、缺 `cli` 制品、制品文件名与版本不一致、feed 文件不存在 → 全部退出 1 且错误可辨；`install.json`/`atlas.exe`/`update-state.json` 哈希不变，日志 `result=failed stage=feed`；CheckOnly + 坏 feed 也零写入。`http://` `-FeedUrl` → 退出 2、零写入。`install.json` 缺失 → 退出 2，空目录仍为空；不存在的 InstallDir 不会被创建（退出 2）。
- **篡改拒装**：9.9.9 已装，feed 10.0.0 + 篡改过 1 字节的 CLI zip（sums 保持原值）→ 更新退出 1，输出包含安装器的 `SHA256 mismatch` 与 `installer failed with exit code`；`install.json`、`atlas.exe`、`update-state.json` 与更新前字节一致；旧 `atlas.exe` 仍能运行并打印 9.9.9；日志 `result=failed stage=installer`、`installerExit=1`；无 staging/backup/tmp 残留。另改 `SHA256SUMS.txt` 为全 0 → quiet 更新退出 1、stderr 仍给出 `SHA256 mismatch`，安装与状态不变。
- **full 路径**：full 的 CheckOnly 显示 `mode full` 且 action 不含 `-Lite`；不传 `-NoPath` 的 quiet 更新仍成功（更新器强制传 `-NoPath` 给安装器，全局 PATH 不变）；更新后 `install.json` 为 9.9.9/full，CLI 与 Studio 组件 sha 都等于合成 feed；`studio\autoatlas-desktop.exe` 存在；状态 `updated/full`；第二次运行 up-to-date。
- **计划任务（真实 `schtasks`）**：用唯一临时任务名 `AutoAtlas Update Test <guid8>`、`-TaskTime 09:37`、`-Quiet` 注册 → 退出 0；`schtasks /Query /XML` 可解析，验证 Command=`powershell.exe`；Arguments 包含 `-NoProfile -ExecutionPolicy Bypass -File "<InstallDir>\update.ps1" -InstallDir "<InstallDir>" -Quiet -NoPath`；`StartBoundary` 的 `T09:37:00`、`DaysInterval=1`；`LogonType=InteractiveToken`。`<InstallDir>\update.ps1` 与源脚本哈希相同；`update-state.autoupdate` 记录 `registered=true/taskName/taskTime/schedule`，此前更新字段（`lastUpdatedAt`、`toVersion`、`result=updated`）保持不变，`install.json` 与两个 exe 哈希不变（注册不触发更新）；日志最后一行 `result=registered` 而非 `updated`。随后模拟“注册存在时定时任务运行”：full 安装用 feed 10.0.0 + 有效 dist 从 9.9.9 更新到 10.0.0，退出 0；`update-state.json` 变为 `result=updated / fromVersion=9.9.9 / toVersion=10.0.0`，同时 `autoupdate.registered=true / taskName / taskTime=09:37` 保留，任务仍可被 `/Query` 查到（验证更新后不会丢掉自动更新登记）。
- **任务清理**：`-UnregisterAutoUpdate` 退出 0、`was removed`、随后 `/Query` 查不到；状态置 `registered=false` 且有 `unregisteredAt`，旧更新字段保留；再次取消 → 退出 0、`not registered`（幂等）；日志 `result=unregistered`。非法 `-TaskTime 25:99` → 退出 2 且未创建任务。测试 `finally` 还有兜底删除；最终 `/Query` 失败即无残留，`Get-ScheduledTask` 复查 `AutoAtlas Update*` 为 0。
- **全局不变量**：User PATH 与测试前完全相同；真实 `%LOCALAPPDATA%\AutoAtlas` 不存在且测试后仍不存在；无测试计划任务残留。

> 合成桩说明：测试不是把真实 0.3.0 zip 简单改名成 9.9.9（真实 `atlas.exe --version` 会打印 0.3.0，安装器的版本验证会正确拒绝）。`test-update.ps1` 用系统 `csc.exe` 在临时目录编译仅打印 `AutoAtlas <version>` 的小桩 exe，装进临时 zip，再让**未修改的真实 `install.ps1`** 去校验/解压/运行它；真实基线 0.3.0 使用 `AutoAtlas-releases` 的真实 CLI/Studio zips。桩与合成 dist 都只存在于测试临时目录并在结束时删除，不进入产品、仓库或真实安装。

### 未验证/未覆盖（不要当作已完成）

- **PowerShell 7 未实测**：本机只发现 `powershell.exe` 5.1；脚本避免 PS7 专有依赖并采用双版本兼容写法（如 `Start-Process` 原始参数字符串传 `/TR` 以规避 5.1 与 7 的原生参数引号差异），但没有 PS7 运行证据。
- **默认在线路径未实测**：自动化测试全离线。编写时对 `raw.githubusercontent.com` 的 HTTPS 探测在本构建环境失败（“基础连接已关闭: 发送时发生错误”），因此不能声称默认 feed 下载、默认 installer 下载或在线 GitHub Releases 安装已验证；`Invoke-WebRequest` 相关分支只经本地 feed/本地 installer 覆盖。请在可联网机器先运行 `-CheckOnly` 验证网络/代理后再启用自动任务。
- **计划任务到点自动触发未等待验证**：只验证了真实注册、任务 XML（命令/参数/每日时间/登录类型）与删除；没有等到 09:37 让它自动运行（也避免触发真实网络更新）。action 使用的就是普通 `update.ps1 -Quiet -NoPath`，其手动/quiet 路径已测。
- **运行中 exe 锁定/文件占用**：未实测；依赖 `install.ps1` 既有回滚逻辑，见“安全模型与边界”。
- **非提权以外的账户形态**：本次会话已确认非管理员，但未在标准用户之外的域账户/受策略限制的 Task Scheduler/服务账户、非英文系统 locale、Windows Server 上测试；`schtasks` 输出文本解析以退出码为主。
- **安装器自身回滚/清理边界**：`update.ps1` 测试覆盖了校验失败时安装不变；没有在归档解压中段失败或备份清理被锁的场景下重测 `install.ps1` 的回滚（那属于 `test-install.ps1` 的范围，且其基线不得被本任务改动）。
- 未测试超长 `InstallDir` 接近 `schtasks` 命令长度上限、路径含特殊 shell 字符（引号不允许出现在 Windows 路径；`&`、括号、中文等未逐一实测）、代理/企业 TLS 拦截、SmartScreen/杀软拦截、磁盘满、断电。
- 无并发锁设计/测试；未测试多用户同时更新同一目录。
- **安装器 `-AutoUpdate` 集成路径**不在 `scripts/test-update.ps1` 的 133 checks 内；该路径由 install-ux 的 `scripts/test-install.ps1`（152→218 checks）覆盖。本次仅同步文档，没有重跑安装器测试套件。

## 后续方向

- **签名与独立更新根**：对 feed/清单做离线密钥签名（如 minisign/Ed25519），把公钥固化进脚本/安装器或 Tauri updater；签名根与 GitHub 发布权限分离；至少对 manifest 签名并把哈希清单也签掉（防止同源篡改）。当前同源 SHA256 仅完整性校验，不是签名。
- **防降级/防冻结**：单调版本/回滚计数、最低支持版本、feed 过期提示、按平台/架构/频道分层授权。
- **发布工程**：灰度百分比/分频道、可回退的上一版本备份与 `update --rollback`、delta 更新、断点续传、发布后在线 E2E（真实 newest release 下载+校验）、PS7 CI、Windows 多 locale/账户矩阵。
- **桌面体验**：Tauri updater/托盘提示/下载进度/版本与更新日志 UI；如引入常驻服务/后台代理，需要单独设计权限、升级与卸载。
- **并发与锁**：更新锁/重启管理器（检测占用进程、提示关闭后更新），避免与运行中的 CLI/Studio 冲突；目前需用户先关闭应用。
- **代码签名/杀软兼容**：对 `atlas.exe`、Studio 安装包/脚本分发链做签名和 SmartScreen 验证。

## 安装器 `-AutoUpdate` 已实现（显式 opt-in）

> 状态：`scripts/install.ps1` 已接入 `-AutoUpdate`（由 install-ux 实现；安装器测试 152→218 checks）。本节描述现有行为，不再是待做的改动建议。本次只同步了 `docs/UPDATES.md` 的过时表述，未改代码、测试或 `docs/en`。

```powershell
# 安装（默认 full；或 -Lite 只装 CLI）成功后登记每日自动更新
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install.ps1 -Lite -AutoUpdate
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install.ps1 -AutoUpdate -TaskName "AutoAtlas Auto Update" -TaskTime 09:00 -NoPath

# 取消（默认名/目录；自定义时传相同 -TaskName/-InstallDir）
powershell -NoProfile -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\AutoAtlas\update.ps1" -UnregisterAutoUpdate
```

| 行为 | 说明 |
| --- | --- |
| 默认关 | 仅显式 `-AutoUpdate` 才登记；`-TaskName`/`-TaskTime` 只在 `-AutoUpdate` 时生效，未传时被忽略。默认任务名 `AutoAtlas Auto Update`、默认 `09:00`。 |
| 安装成功后才登记 | 在安装验证通过、`install.json` 已写入、摘要输出之后，安装器用 Windows PowerShell 子进程运行 `update.ps1 -RegisterAutoUpdate -InstallDir <InstallDir> -TaskName <TaskName> -TaskTime <TaskTime>`（当前用户，无需管理员）。不拉 feed、不立即更新。 |
| 找不到 update.ps1 | 优先使用与 `install.ps1` 同目录的脚本；不存在则从 main 分支 raw 下载 `scripts/update.ps1` 到临时文件后调用，结束后清理临时文件。 |
| 失败仅 warning | 注册失败（任务名/时间非法、schtasks 权限/环境、脚本下载失败等）时打印 warning 与手动重试命令；**不回滚已安装文件，安装器退出码仍为 0**。`-SkipCli` 或 `install.json` 写失败时同样 warning 跳过注册。 |
| 无 flag 不碰 update 文件 | 不查找、不下载、不执行 update 脚本；不创建 `update.ps1`、`update-state.json`、`update.log`；不创建或改动计划任务（同目录即使有 update 脚本也不会执行）。 |
| lite/full | `-Lite -AutoUpdate` 支持并保持 lite 布局（仅 CLI）；默认 full + `-AutoUpdate` 同样支持。 |
| 后续更新 | 登记的是同一个当前用户每日任务：之后每次按计划运行 `update.ps1 -Quiet -NoPath`，有更新才调用 `install.ps1`（更新器的调用不带 `-AutoUpdate`，不会重复登记；既有任务保留）。 |
| 集成测试 | `scripts/test-install.ps1`（install-ux：**152→218 checks**）覆盖上述安装器路径、无 flag 不触碰 update 文件、唯一临时任务名清理等；`scripts/test-update.ps1` 的 **133 checks** 只覆盖更新器自身。本次文档同步未改代码/测试；未重跑安装器套件，同步后复跑 `test-update.ps1` 仍为 133/133。 |

---

*本文档对应的更新器为 `scripts/update.ps1`，离线端到端测试为 `scripts/test-update.ps1`。脚本在 Windows PowerShell 5.1.26100.10248、非提权会话下实测 133/133 通过；安装器 `-AutoUpdate` 集成路径由 `scripts/test-install.ps1` 覆盖（install-ux：152→218 checks）。未验证项见“测试与证据 → 未验证/未覆盖”。*
