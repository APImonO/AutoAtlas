# AutoAtlas 第三方依赖许可声明（Third-Party Notices）

> 本文件由 [`scripts/sbom.py`](../scripts/sbom.py) 根据 `cargo metadata --format-version 1 --locked` 自动生成，请勿手工编辑。
> 重新生成：`python3 scripts/sbom.py --write`；一致性校验：`python3 scripts/sbom.py --check`。

根项目 **AutoAtlas**（`autoatlas` 0.3.0）的许可证为 **`Apache-2.0`**（来自 `Cargo.toml`；许可证全文见仓库根目录 [`LICENSE`](../LICENSE)）。下文只列第三方 crate；根项目在 SBOM 中作为 `metadata.component`（`type: application`，`bom-ref: pkg:cargo/autoatlas@0.3.0`）出现，不重复列入 `components`。

## 摘要

- 第三方 crate：**113** 个（不含根项目）；`cargo metadata` 包总数（含根项目）：114 个。
- 许可证来源：各 crate 的 `Cargo.toml` `license` 字段（`cargo metadata` 的 `license`）。未联网下载各 crate 的 LICENSE 文本，未逐文件审计；本表**不构成法律意见**。
- 有效 SPDX 表达式（SBOM 写入 `licenses[].expression`）：109 个。
- 非 SPDX 表达式（原样保留为 SBOM `licenses[].license.name`，不改写、不猜测）：4 个。
- 未知许可证（metadata `license` 为空/缺失；SBOM `licenses: []` 且组件 `properties` 标 `autoatlas:license-status=unknown`）：**0** 个。
- SBOM 依赖图：114 个 `bom-ref` 条目（根项目 + 全部第三方组件），189 条直接依赖边；取自 `cargo metadata` 的 `resolve.nodes[].deps[].pkg`（去重；含 dev/build 与其它 target 条件边）。

### 非 SPDX 表达式（Cargo 旧式声明等，原样保留）

- `curve25519-dalek-derive` 0.1.1 — `MIT/Apache-2.0`
- `same-file` 1.0.6 — `Unlicense/MIT`
- `version_check` 0.9.5 — `MIT/Apache-2.0`
- `walkdir` 2.5.1 — `Unlicense/MIT`

## 第三方 crate 清单

按 crate 名称、版本排序；许可证列为 `Cargo.toml` 声明的原值，`Repository` 取自 metadata 的 `repository` 字段（缺失显示 `—`）。

| Crate | Version | License（metadata 原值） | Repository |
|---|---|---|---|
| aho-corasick | 1.1.5 | `Unlicense OR MIT` | https://github.com/BurntSushi/aho-corasick |
| android_system_properties | 0.1.7 | `MIT OR Apache-2.0` | https://github.com/nical/android_system_properties |
| anstream | 1.0.1 | `MIT OR Apache-2.0` | https://github.com/rust-cli/anstyle.git |
| anstyle | 1.0.15 | `MIT OR Apache-2.0` | https://github.com/rust-cli/anstyle.git |
| anstyle-parse | 1.0.1 | `MIT OR Apache-2.0` | https://github.com/rust-cli/anstyle.git |
| anstyle-query | 1.1.6 | `MIT OR Apache-2.0` | https://github.com/rust-cli/anstyle.git |
| anstyle-wincon | 3.0.12 | `MIT OR Apache-2.0` | https://github.com/rust-cli/anstyle.git |
| anyhow | 1.0.105 | `MIT OR Apache-2.0` | https://github.com/dtolnay/anyhow |
| autocfg | 1.5.2 | `Apache-2.0 OR MIT` | https://github.com/cuviper/autocfg |
| base64ct | 1.8.3 | `Apache-2.0 OR MIT` | https://github.com/RustCrypto/formats |
| bitflags | 2.13.4 | `MIT OR Apache-2.0` | https://github.com/bitflags/bitflags |
| block-buffer | 0.10.4 | `MIT OR Apache-2.0` | https://github.com/RustCrypto/utils |
| bstr | 1.14.0 | `MIT OR Apache-2.0` | https://github.com/BurntSushi/bstr |
| bumpalo | 3.20.4 | `MIT OR Apache-2.0` | https://github.com/fitzgen/bumpalo |
| cc | 1.16.0 | `MIT OR Apache-2.0` | https://github.com/rust-lang/cc-rs |
| cfg-if | 1.0.5 | `MIT OR Apache-2.0` | https://github.com/rust-lang/cfg-if |
| chrono | 0.4.46 | `MIT OR Apache-2.0` | https://github.com/chronotope/chrono |
| clap | 4.6.10 | `MIT OR Apache-2.0` | https://github.com/clap-rs/clap |
| clap_builder | 4.6.10 | `MIT OR Apache-2.0` | https://github.com/clap-rs/clap |
| clap_derive | 4.6.9 | `MIT OR Apache-2.0` | https://github.com/clap-rs/clap |
| clap_lex | 1.1.2 | `MIT OR Apache-2.0` | https://github.com/clap-rs/clap |
| colorchoice | 1.0.6 | `MIT OR Apache-2.0` | https://github.com/rust-cli/anstyle.git |
| const-oid | 0.9.6 | `Apache-2.0 OR MIT` | https://github.com/RustCrypto/formats/tree/master/const-oid |
| core-foundation-sys | 0.8.7 | `MIT OR Apache-2.0` | https://github.com/servo/core-foundation-rs |
| cpufeatures | 0.2.17 | `MIT OR Apache-2.0` | https://github.com/RustCrypto/utils |
| crypto-common | 0.1.7 | `MIT OR Apache-2.0` | https://github.com/RustCrypto/traits |
| curve25519-dalek | 4.1.4 | `BSD-3-Clause` | https://github.com/dalek-cryptography/curve25519-dalek/tree/main/curve25519-dalek |
| curve25519-dalek-derive | 0.1.1 | `MIT/Apache-2.0` | https://github.com/dalek-cryptography/curve25519-dalek |
| der | 0.7.10 | `Apache-2.0 OR MIT` | https://github.com/RustCrypto/formats/tree/master/der |
| digest | 0.10.7 | `MIT OR Apache-2.0` | https://github.com/RustCrypto/traits |
| ed25519 | 2.2.3 | `Apache-2.0 OR MIT` | https://github.com/RustCrypto/signatures/tree/master/ed25519 |
| ed25519-dalek | 2.2.0 | `BSD-3-Clause` | https://github.com/dalek-cryptography/curve25519-dalek/tree/main/ed25519-dalek |
| equivalent | 1.0.3 | `Apache-2.0 OR MIT` | https://github.com/indexmap-rs/equivalent |
| errno | 0.3.15 | `MIT OR Apache-2.0` | https://github.com/lambda-fairy/rust-errno |
| fastrand | 2.5.0 | `Apache-2.0 OR MIT` | https://github.com/smol-rs/fastrand |
| fiat-crypto | 0.2.9 | `MIT OR Apache-2.0 OR BSD-1-Clause` | https://github.com/mit-plv/fiat-crypto |
| find-msvc-tools | 0.1.18 | `MIT OR Apache-2.0` | https://github.com/rust-lang/cc-rs |
| futures-core | 0.3.34 | `MIT OR Apache-2.0` | https://github.com/rust-lang/futures-rs |
| futures-task | 0.3.34 | `MIT OR Apache-2.0` | https://github.com/rust-lang/futures-rs |
| futures-util | 0.3.34 | `MIT OR Apache-2.0` | https://github.com/rust-lang/futures-rs |
| generic-array | 0.14.7 | `MIT` | https://github.com/fizyk20/generic-array.git |
| getrandom | 0.2.17 | `MIT OR Apache-2.0` | https://github.com/rust-random/getrandom |
| getrandom | 0.4.4 | `MIT OR Apache-2.0` | https://github.com/rust-random/getrandom |
| globset | 0.4.22 | `Unlicense OR MIT` | https://github.com/BurntSushi/ripgrep/tree/master/crates/globset |
| hashbrown | 0.17.2 | `MIT OR Apache-2.0` | https://github.com/rust-lang/hashbrown |
| heck | 0.5.0 | `MIT OR Apache-2.0` | https://github.com/withoutboats/heck |
| iana-time-zone | 0.1.65 | `MIT OR Apache-2.0` | https://github.com/strawlab/iana-time-zone |
| iana-time-zone-haiku | 0.1.2 | `MIT OR Apache-2.0` | https://github.com/strawlab/iana-time-zone |
| indexmap | 2.15.0 | `Apache-2.0 OR MIT` | https://github.com/indexmap-rs/indexmap |
| is_terminal_polyfill | 1.70.2 | `MIT OR Apache-2.0` | https://github.com/polyfill-rs/is_terminal_polyfill |
| itoa | 1.0.19 | `MIT OR Apache-2.0` | https://github.com/dtolnay/itoa |
| js-sys | 0.3.109 | `MIT OR Apache-2.0` | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/js-sys |
| libc | 0.2.192 | `MIT OR Apache-2.0` | https://github.com/rust-lang/libc |
| linux-raw-sys | 0.12.1 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | https://github.com/sunfishcode/linux-raw-sys |
| log | 0.4.35 | `MIT OR Apache-2.0` | https://github.com/rust-lang/log |
| memchr | 2.8.4 | `Unlicense OR MIT` | https://github.com/BurntSushi/memchr |
| num-traits | 0.2.19 | `MIT OR Apache-2.0` | https://github.com/rust-num/num-traits |
| once_cell | 1.21.4 | `MIT OR Apache-2.0` | https://github.com/matklad/once_cell |
| once_cell_polyfill | 1.70.2 | `MIT OR Apache-2.0` | https://github.com/polyfill-rs/once_cell_polyfill |
| pin-project-lite | 0.2.19 | `Apache-2.0 OR MIT` | https://github.com/taiki-e/pin-project-lite |
| pkcs8 | 0.10.2 | `Apache-2.0 OR MIT` | https://github.com/RustCrypto/formats/tree/master/pkcs8 |
| proc-macro2 | 1.0.113 | `MIT OR Apache-2.0` | https://github.com/dtolnay/proc-macro2 |
| quote | 1.0.47 | `MIT OR Apache-2.0` | https://github.com/dtolnay/quote |
| r-efi | 7.2.0 | `MIT OR Apache-2.0 OR LGPL-2.1-or-later` | https://github.com/r-efi/r-efi |
| rand_core | 0.6.4 | `MIT OR Apache-2.0` | https://github.com/rust-random/rand |
| regex | 1.13.2 | `MIT OR Apache-2.0` | https://github.com/rust-lang/regex |
| regex-automata | 0.4.19 | `MIT OR Apache-2.0` | https://github.com/rust-lang/regex |
| regex-syntax | 0.8.12 | `MIT OR Apache-2.0` | https://github.com/rust-lang/regex |
| rustc_version | 0.4.1 | `MIT OR Apache-2.0` | https://github.com/djc/rustc-version-rs |
| rustix | 1.1.7 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | https://github.com/bytecodealliance/rustix |
| rustversion | 1.0.23 | `MIT OR Apache-2.0` | https://github.com/dtolnay/rustversion |
| ryu | 1.0.23 | `Apache-2.0 OR BSL-1.0` | https://github.com/dtolnay/ryu |
| same-file | 1.0.6 | `Unlicense/MIT` | https://github.com/BurntSushi/same-file |
| semver | 1.0.28 | `MIT OR Apache-2.0` | https://github.com/dtolnay/semver |
| serde | 1.0.230 | `MIT OR Apache-2.0` | https://github.com/serde-rs/serde |
| serde_core | 1.0.230 | `MIT OR Apache-2.0` | https://github.com/serde-rs/serde |
| serde_derive | 1.0.230 | `MIT OR Apache-2.0` | https://github.com/serde-rs/serde |
| serde_json | 1.0.158 | `MIT OR Apache-2.0` | https://github.com/serde-rs/json |
| serde_yaml | 0.9.34+deprecated | `MIT OR Apache-2.0` | https://github.com/dtolnay/serde-yaml |
| sha2 | 0.10.9 | `MIT OR Apache-2.0` | https://github.com/RustCrypto/hashes |
| shlex | 2.0.1 | `MIT OR Apache-2.0` | https://github.com/comex/rust-shlex |
| signature | 2.2.0 | `Apache-2.0 OR MIT` | https://github.com/RustCrypto/traits/tree/master/signature |
| slab | 0.4.12 | `MIT` | https://github.com/tokio-rs/slab |
| spki | 0.7.3 | `Apache-2.0 OR MIT` | https://github.com/RustCrypto/formats/tree/master/spki |
| strsim | 0.11.1 | `MIT` | https://github.com/rapidfuzz/strsim-rs |
| subtle | 2.6.1 | `BSD-3-Clause` | https://github.com/dalek-cryptography/subtle |
| syn | 2.0.119 | `MIT OR Apache-2.0` | https://github.com/dtolnay/syn |
| syn | 3.0.14 | `MIT OR Apache-2.0` | https://github.com/dtolnay/syn |
| tempfile | 3.27.0 | `MIT OR Apache-2.0` | https://github.com/Stebalien/tempfile |
| tokio | 1.55.1 | `MIT` | https://github.com/tokio-rs/tokio |
| typenum | 1.20.1 | `MIT OR Apache-2.0` | https://github.com/paholg/typenum |
| unicode-ident | 1.0.27 | `(MIT OR Apache-2.0) AND Unicode-3.0` | https://github.com/dtolnay/unicode-ident |
| unsafe-libyaml | 0.2.11 | `MIT` | https://github.com/dtolnay/unsafe-libyaml |
| utf8parse | 0.2.2 | `Apache-2.0 OR MIT` | https://github.com/alacritty/vte |
| version_check | 0.9.5 | `MIT/Apache-2.0` | https://github.com/SergioBenitez/version_check |
| walkdir | 2.5.1 | `Unlicense/MIT` | https://github.com/BurntSushi/walkdir |
| wasi | 0.11.1+wasi-snapshot-preview1 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | https://github.com/bytecodealliance/wasi |
| wasm-bindgen | 0.2.132 | `MIT OR Apache-2.0` | https://github.com/wasm-bindgen/wasm-bindgen |
| wasm-bindgen-macro | 0.2.132 | `MIT OR Apache-2.0` | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/macro |
| wasm-bindgen-macro-support | 0.2.132 | `MIT OR Apache-2.0` | https://github.com/wasm-bindgen/wasm-bindgen/tree/main/crates/macro-support |
| wasm-bindgen-shared | 0.2.132 | `MIT OR Apache-2.0` | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/shared |
| winapi-util | 0.1.11 | `Unlicense OR MIT` | https://github.com/BurntSushi/winapi-util |
| windows-core | 0.62.2 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| windows-implement | 0.60.2 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| windows-interface | 0.59.3 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| windows-link | 0.101.0 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| windows-link | 0.2.1 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| windows-result | 0.4.1 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| windows-strings | 0.5.1 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| windows-sys | 0.101.0 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| windows-sys | 0.61.2 | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| zeroize | 1.9.2 | `Apache-2.0 OR MIT` | https://github.com/RustCrypto/utils |
| zmij | 1.0.23 | `MIT` | https://github.com/dtolnay/zmij |

## 说明

- SBOM 中第三方组件的 `bom-ref` 与 `purl` 均为 `pkg:cargo/<name>@<version>`；根项目的 `bom-ref` 为 `pkg:cargo/autoatlas@0.3.0`。
- SPDX 判定基于脚本内置的 license ID / exception 快照（`spdx-license-ids` 3.0.21、`spdx-exceptions` 2.5.0）。不在快照内的标识符不会被改写成 `expression`，而是以原始声明作为 `license.name` 保留。
- 未被识别为 SPDX 表达式的声明（如 `MIT/Apache-2.0`、`Unlicense/MIT` 这类 Cargo 旧式斜杠写法）不是合法 SPDX 表达式，因此不擅自转换为 `OR`，只按 `license.name` 原样呈现。
- 许可证文本与版权声明以各 crate 发布包内的文件为准；本清单只记录 metadata 声明，不是法律意见，也不代表已审计源代码。
- 覆盖范围是 `cargo metadata` 按 `Cargo.lock` 解析到的全部包（含 dev、build 及其它 target 条件依赖），不等同于发布二进制的实际运行时成分，也不涵盖 Rust 工具链、系统库或 CI 依赖。
- 本文件不含时间戳；相同的 `Cargo.lock`/metadata 输入重复生成时字节一致。
