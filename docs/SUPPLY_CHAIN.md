# AutoAtlas 供应链基线：SBOM 与第三方声明

> 适用于 AutoAtlas `0.3.0`（`Cargo.toml` / `Cargo.lock`）。本页说明当前**已做**的依赖清单基线与**未做**的安全能力。清单不等于漏洞结论，也不等于许可证合规意见。

## 产物与入口

| 文件 | 作用 |
|---|---|
| [`scripts/sbom.py`](../scripts/sbom.py) | 生成/校验脚本（Python 3 标准库；唯一子进程是 `cargo metadata --format-version 1 --locked`） |
| [`sbom/autoatlas.cdx.json`](../sbom/autoatlas.cdx.json) | 确定性 CycloneDX 1.5 JSON：根项目 `metadata.component`（`type: application`）+ 全部第三方 crate（`type: library`）+ resolve 直接依赖图 |
| [`docs/THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) | 由同一份 metadata 生成的第三方声明：crate / version、metadata `license` 原值、repository、未知与非 SPDX 声明统计 |
| [`Cargo.lock`](../Cargo.lock) | 依赖版本的事实来源；`--locked` 保证生成不会修改锁文件 |

## 本地使用

前置：Python 3（无第三方包）与 `cargo` 在 `PATH` 中（Rust 工具链，例如 `$HOME/.cargo/bin`）。

```bash
python3 scripts/sbom.py --write    # 重新生成上面两个产物
python3 scripts/sbom.py --check    # 按当前 Cargo.lock 重新计算并逐字节比较；一致 exit 0，缺失/不一致 exit 1
python3 scripts/sbom.py --check --root /path/to/AutoAtlas   # 指定仓库根；默认是 scripts/ 的上一级
```

- `--check` 只读：分别输出两个产物的字节数与 SHA-256，以及组件、许可证、依赖统计；`--write` 写入后打印同样信息。Windows 下可用 `python scripts/sbom.py --write`。
- 脚本自身不发起网络请求，不调用 `cargo update` / `cargo add`；只调用 `cargo metadata --format-version 1 --locked`。若本机 cargo 缓存缺 crate，cargo 可能自行访问 crates.io 补齐缓存（不改变 `Cargo.lock`）；完全离线环境可先 `cargo fetch --locked`。
- 退出码：`0` 成功/一致，`1` 仅用于 `--check` 发现缺失或内容过时，`2` 运行错误（缺 `cargo`、`Cargo.toml` 不在 root、`cargo metadata` 失败、metadata 结构异常等，错误写到 stderr）。

## 覆盖范围

- **依赖清单**：`cargo metadata` 返回的全部 `packages`（由 `Cargo.lock` 与 resolve 图决定）。包含根项目与第三方依赖，包含 dev-dependencies、build-dependencies 及其它 target 条件的依赖；这是锁文件的完整解析图，不是仅当前平台实际编译的 crate 子集。
- **组成**：`metadata.component` 为根项目（`type: application`，`bom-ref` = `purl` = `pkg:cargo/<name>@<version>`，许可证取 `Cargo.toml` 的 `license`，当前为 `Apache-2.0`）；`components` 为除根项目外的全部包（`type: library`，`bom-ref` 与 `purl` 相同，不重复列入根项目）；`dependencies` 覆盖根项目与全部组件（叶子也保留空 `dependsOn`）。直接依赖取自 `resolve.nodes[].deps[].pkg`，去重并排序，不区分 normal/dev/build/target 边种类。
- **许可证（仅 metadata 声明）**：只取 `cargo metadata` 的 `license` 字段，不联网抓取 LICENSE 文本、不逐文件审计、不判断许可证义务或兼容性。分类规则：
  - 合法 SPDX 表达式（按脚本内置 SPDX ID / exception 快照校验：`spdx-license-ids` 3.0.21、`spdx-exceptions` 2.5.0）→ `licenses: [{"expression": "..."}]`；
  - 非空但不是可识别 SPDX 表达式的声明（如 Cargo 旧式 `MIT/Apache-2.0`、`Unlicense/MIT`）→ 原样写入 `licenses: [{"license": {"name": "..."}}]`，组件 `properties` 标 `autoatlas:license-status = non-spdx-declaration`，**不改写、不猜测**；
  - `license` 为空/缺失 → `licenses: []`，`properties` 标 `autoatlas:license-status = unknown`；notices 中显示 `UNKNOWN`、单独计数并单列。
- **确定性**：不写时间戳、`serialNumber`、UUID、随机数、主机路径或运行时长；组件按 `bom-ref` 排序，依赖条目按 `ref` 排序、`dependsOn` 按 purl 排序，notices 行按 crate name / version 排序；UTF-8 无 BOM、LF 换行、`sort_keys=True`。相同 `Cargo.lock`/metadata 输入重复 `--write` 字节一致，`--check` 逐字节比较。
- **结构自检**：脚本在写出前用 `json` 与 `_self_check` 校验可解析性、组件字段、`purl == bom-ref`、`dependencies` 覆盖全部 `bom-ref` 且无悬空引用；未运行 CycloneDX 官方 JSON Schema 校验器，也未在本仓库接入 schema 校验依赖。

当前组件数、未知许可证数、依赖节点/边数及两个产物的 SHA-256，以 `python3 scripts/sbom.py --check` 的实时输出为准（摘要也会写入 notices 头部）；本页不复制可能随 `Cargo.lock` 变化的数字。

## 未做 / 明确限制

- **未做漏洞扫描**：未接入 `cargo audit` / RustSec / OSV / Dependabot 等；SBOM 只是清单，不能证明依赖无已知漏洞。
- **未做许可证策略**：没有 allow/deny 列表、copyleft 判定或违规则失败的门禁；不提供法律意见。
- **未做 SBOM 签名 / attestation**：没有签名、SLSA provenance、透明日志或发布物绑定；`sbom/autoatlas.cdx.json` 与 notices 是仓库内可编辑文件，只能靠 `--check` 与代码评审发现漂移。
- **未做 CI 强制**：本项没有修改 `.github/workflows`；目前需要人工运行 `--check`，是否加门禁由维护者决定。`--check` 依赖 cargo 与 `Cargo.lock`，在 CI 中会由 cargo 拉取 crate 以生成 metadata。
- **不含非 Cargo 成分**：Rust 工具链、系统库、GitHub Actions 或其它语言的包不在本清单内。
- **不是二进制组成分析**：不从构建产物反向识别实际链接/打包的库，也不审计 crate 源码；许可证文本与版权声明以各 crate 发布包内文件为准。
- **快照边界**：SPDX ID 列表是内置快照；合法但不在快照内的新标识符会退化为 `license.name`（保守处理，不会猜成别的许可证）。

## 变更流程

`Cargo.lock` 或 `Cargo.toml` 变化后：`python3 scripts/sbom.py --write` → `python3 scripts/sbom.py --check` → 一并提交 `Cargo.lock`、`sbom/autoatlas.cdx.json`、`docs/THIRD_PARTY_NOTICES.md`。`--check` 失败表示产物已过时（或生成器/环境异常）；不要手改生成物来绕过校验。
