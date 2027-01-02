# 独立离线验证器：`scripts/verify_proof.mjs`（Node.js 标准库）

> 状态：**已实现**（`scripts/verify_proof.mjs`、`scripts/test_verify_proof.mjs`、固定 fixtures
> [`examples/change-proof-verification/`](../examples/change-proof-verification/README.md)）。
> 它与 Rust `atlas proof verify` 是**两套独立实现**：Node 侧只用 Node.js >= 18 的标准库
> （`node:crypto` / OpenSSL、`node:fs`），**零 npm 依赖**、不读也不执行任何 Rust 代码或构建产物。
>
> 它做什么：重算 Change Proof 的 canonical `proofHash`；可选地用 Ed25519 验证签名；并按调用方给出的
> 信任根（`--public-key` / `--allowed-keys`）判断签名是否可信。
> 它**不**做什么：不重验 proof 记录的事实、不重跑 agent/命令/评估、不读仓库或 artifacts、不证明签名者身份/时间，
> 也不解决公钥如何被信任、撤销、透明日志或时间戳。详见 §10。

相关：[`docs/CHANGE_PROOF.md`](CHANGE_PROOF.md)（proof 格式、`proofHash`、签名规范、Rust 侧限制）、
[`docs/en/VERIFY_PROOF.md`](en/VERIFY_PROOF.md)（英文）、
[`scripts/verify_proof.mjs`](../scripts/verify_proof.mjs)、[`scripts/test_verify_proof.mjs`](../scripts/test_verify_proof.mjs)、
[`examples/change-proof-verification/README.md`](../examples/change-proof-verification/README.md)。

---

## 1. 为什么要有独立验证器

Rust `atlas proof verify` 与 proof 生成器、签名器在同一个仓库、同一种语言、同一组 crate（`sha2` + `ed25519-dalek`）。
如果 canonical JSON 或验签实现有 bug，单一实现很容易「自己验自己」都过。`scripts/verify_proof.mjs` 是第二个实现：

- **不同语言 / 不同密码库**：JavaScript（Node.js 标准库）与 `node:crypto`（OpenSSL）做 sha256 与 Ed25519 验证；
  Rust 侧用 `sha2` 与 `ed25519-dalek`。两边都能验证同一份 Rust 生成/签名的固定 fixture。
- **不同进程 / 不共享代码**：Node 脚本只读 JSON 文件（proof / signature / 公钥 / allowlist），不 `require`/导入 Rust 产物，
  不调用 `atlas`，不执行 proof 中的任何内容。
- **信任策略**：Node 侧额外实现 `--allowed-keys` 公钥白名单（Rust CLI 只有显式 `--public-key`），把「这个签名在数学上有效」
  与「这把公钥是否被调用方信任」分开。

它**不能**证明任何实现没有 bug；两个独立实现 + 固定 fixtures 只是降低单一实现自证的风险。推荐两者都跑（§9）。

---

## 2. 环境与运行

- Node.js **>= 18**（本机用 v26.15.1 实测；CI 的 `docs-check` job 在 `ubuntu-latest` 上运行同一脚本）。
- 无 `npm install`、无 `node_modules`、无网络、无 Rust/cargo 依赖。
- 所有相对路径按**调用时 cwd** 解析；下列示例均假定在仓库根目录运行。

```text
node scripts/verify_proof.mjs <PROOF.json> [--signature <SIG.json>] [--public-key <PUB.json|64hex>]
                              [--allowed-keys <KEYS.json>] [--require-signature] [--json]
```

| 参数 | 含义 |
|---|---|
| `<PROOF.json>` | 要验证的 Change Proof（`autoatlas.change_proof` schemaVersion `"1"`）文件；必填 |
| `--signature <SIG.json>` | `atlas proof sign` 生成的签名 JSON；给了它就必须至少给一个信任根（`--public-key` / `--allowed-keys`），否则**用法错误 exit 2** |
| `--public-key <PUB.json\|64hex>` | 单个显式 Ed25519 公钥（`keygen` 的 `.pub.json`、最小 `{"publicKey":"<64hex>"}`，或直接 64 hex）；作为信任根 |
| `--allowed-keys <KEYS.json>` | 受信任公钥**白名单**（标准格式见 §6）；作为信任根；可同时给多个 key |
| `--require-signature` | 要求存在来自受信任 key 的有效签名；没有 `--signature` 时不通过（exit 1）；没有信任根时**用法错误 exit 2** |
| `--json` | 在 stdout 输出结构化报告（单个 JSON 对象）；否则输出简洁人类可读结果 |
| `-h`, `--help` | 打印用法并以 exit 0 退出 |

参数也接受 `--flag=value` 形式；未知参数、重复给值、缺值、多个位置参数都是**用法错误 exit 2**。

### 2.1 三种典型调用

```console
# 仅 self-integrity（无签名参数）：重算 proofHash；不检查任何签名、不声称信任
$ node scripts/verify_proof.mjs examples/change-proof-verification/proof.json
Proof OK (integrity-only) - examples/change-proof-verification/proof.json
  integrity: valid | hashMatches: true
  proofHash: 6211d0e8ffec4370ced720fe7de79a1dedc3b886dded727d9591b0a79cbce636
  signature: none (integrity-only)
  note: Independent offline verifier …

# 用白名单验签（信任根 = 预先信任的公钥列表；内嵌 key 本身不算信任）
$ node scripts/verify_proof.mjs examples/change-proof-verification/proof.json \
    --signature examples/change-proof-verification/proof.sig.json \
    --allowed-keys examples/change-proof-verification/allowed-keys.json
Proof OK (signed-trusted) - examples/change-proof-verification/proof.json
  integrity: valid | hashMatches: true
  proofHash: 6211d0e8ffec4370ced720fe7de79a1dedc3b886dded727d9591b0a79cbce636
  signature: valid=true trusted=true keyId=sha256:ccfeacc278624ae5e0ab528897e13fd51fbcdb0d8b3656f0d1f43d7bf9fabe54 trustSource=allowed-keys
  note: Independent offline verifier …

# 用单个显式公钥验签（公钥 JSON 文件或 64 hex 均可）
$ node scripts/verify_proof.mjs examples/change-proof-verification/proof.json \
    --signature examples/change-proof-verification/proof.sig.json \
    --public-key examples/change-proof-verification/public-key.json --json
```

> 以上输出（除 `note:` 行的省略）来自已提交 fixture 的真实运行。成功路径 exit 0；失败见 §4。

---

## 3. 验证规则（做了什么）

### 3.1 `proofHash` 重算（canonical JSON）

1. 读 `<PROOF.json>`，`JSON.parse`（容忍 UTF-8 BOM）。
2. 必须是顶层 JSON 对象；`kind` 必须是 `"autoatlas.change_proof"`、`schemaVersion` 必须是 `"1"`；
   `hashAlgorithm` 若存在必须是 `"sha256(canonical-json(body without proofHash))"`。
3. 取顶层对象**去掉 `proofHash` 字段**后的 body，按与 Rust `canonical_json` 相同的规则序列化为 canonical JSON：
   - 对象 key 递归按 **UTF-8 字节序**排序（`Buffer.compare`；与 Rust `String` 的字典序一致，**不是** JS 默认的 UTF-16 排序）；
   - 无空白、紧凑分隔符；数组保持原顺序；
   - 字符串用 `JSON.stringify` 的转义（与 serde_json 对 ASCII/控制字符一致；非 ASCII 原样 UTF-8）；
   - 整数直接输出十进制（必须在 JS 安全整数范围内，否则明确报错）；
   - **唯一的 f64 字段** `changes.budget.maxTotalSeconds` 按 serde_json/ryu 的形态输出（整数值的 float 保留 `.0`，如 `1800.0`）；
   - 其它位置出现非整数、`NaN`/`Infinity`、超出支持范围的浮点 → 明确报错（见 §10）。
4. `computedProofHash = sha256(UTF-8(canonical JSON))` 的小写 hex。
5. 存储的 `proofHash` 必须是 64 位小写 hex，并且 `computedProofHash === proofHash` 才算 `hashMatches`。

`integrity` 为 `valid` 需：顶层是对象 + `kind`/`schemaVersion`/（若存在的）`hashAlgorithm` + `proofHash` 格式 + hash 匹配全部通过。

> Node 验证器**不**做 Rust `atlas proof verify` 的全量 schema / 内部一致性（`basis`、`verified` 推导、计数一致性等）检查——
> 它只重算 hash（+ 可选签名 + 信任）。两者分工见 §9。

### 3.2 可选签名验证

当给了 `--signature`：

- 读并解析签名 JSON；**语法坏 → exit 2**（见 §4）。
- 签名文档必须：对象；`schema == "autoatlas.change_proof_signature"`；`schemaVersion == "1"`；`algorithm == "ed25519"`；
  `proofHash` 为 64 位小写 hex 且 **等于** proof 的 `proofHash`；`publicKey` 为 64 hex；`keyId` 存在且等于
  `"sha256:" + sha256(32 raw public-key bytes)`（也接受裸 64 hex 归一化）；`signature` 为 128 hex（64 字节）；
  `message`（若存在）必须等于 `hex(SIGNATURE_DOMAIN || raw32(proofHash))`。
- 被签 message：`SIGNATURE_DOMAIN = ASCII "autoatlas.change_proof.signature.v1" + 一个 NUL`（36 字节），
  后接 `raw32(proofHash)`（32 字节）——**恰好 68 字节**；与 `docs/CHANGE_PROOF.md` §9.3 相同。
- 用**签名文件内嵌的 `publicKey`** 做一次 Ed25519 自洽性验证：把 32 字节 raw key 拼上 SPKI DER 前缀
  `302a300506032b6570032100`，`crypto.createPublicKey({format:"der", type:"spki"})`，再
  `crypto.verify(null, message, keyObject, signature)`。
  → 这是 `signature.valid`（**仅自洽**：文档格式 + 与 proofHash 绑定 + 在该内嵌 key 下密码学有效）。
- `signature.trusted` **只**由调用方的信任根决定（§5）。内嵌 `publicKey`/`keyId` 从不单独构成信任。
- 任何格式/绑定/验签失败 → `signature.valid=false`；整体 exit 1。

### 3.3 `ok` 的定义

- 有 `--signature`：`ok = integrity.valid && signature.valid && signature.trusted`。
- 没有 `--signature` 且没有 `--require-signature`：`ok = integrity.valid`（integrity-only）。
- 没有 `--signature` 但有 `--require-signature`：`ok = false`，error `required signature missing`（即使 hash 有效也 exit 1）。
- exit code = `ok ? 0 : 1`（退出 2 的用法/输入错误除外，见 §4）。`--json` 的 `ok` 与退出码一致。

---

## 4. 退出码、模式与错误

| 码 | 条件 |
|---|---|
| `0` | `proofHash` 有效（`integrity == valid`），并且：没有签名要求（integrity-only） **或** 提供的签名 `valid && trusted` |
| `1` | 判定级失败：proof 内容不合法（kind/schemaVersion 错、`proofHash` 错/不匹配、不能 canonicalize）；签名内容无效（格式/绑定/Ed25519 验签失败）；签名有效但 key **不受信任**；`--require-signature` 但没给 `--signature`；签名有效但 proof 完整性失败 |
| `2` | 用法/配置/输入错误：未知参数/缺值/多参数；`--signature` 没有信任根；`--require-signature` 没有信任根；给了 `--public-key`/`--allowed-keys` 但既没有 `--signature` 也没有 `--require-signature`；文件缺失/不可读；**proof 或 signature JSON 语法坏**；公钥 JSON / `--allowed-keys` 格式坏（含私钥文档、keyId 不符、重复 key、空名单等） |

- **退出 2 的错误只写 stderr**（`verify_proof: error: …`），stdout 不输出 JSON/人类报告。退出 0/1 时按 `--json` 或人类格式输出。
- 注意与 Rust `atlas proof verify` 的差别：Rust 把「proof 是坏 JSON」视为 invalid **exit 1**；本 Node 验证器按「坏 JSON 是输入/解析错误」视为 **exit 2**。
  两者对「解析成功但内容被篡改」都是 exit 1。

`--json` 报告的 `mode`：

| `mode` | 含义 |
|---|---|
| `"signed-trusted"` | 提供了签名，且 `integrity.valid && signature.valid && signature.trusted`（即 `ok=true` 的签名验证） |
| `"signed-untrusted"` | 提供了签名，但整体不是 `ok`：可能签名无效、key 不受信任，或 proof 完整性失败（看 `signature.valid` / `signature.trusted` / `integrity` / `errors`） |
| `"integrity-only"` | 没有提供 `--signature`（无论是否 `--require-signature`）；`signature=null`，`trust="untrusted-integrity-only"`（若未给信任根） |

> `mode` 是**整体结论分类**：`signed-trusted` 仅在完整 `ok` 时为 true；`signature.valid=true` 但 `trusted=false`（或 integrity 失败）
> 都会得到 `signed-untrusted` / `ok=false` / exit 1。不要把 `signature.valid` 单独当「已验证可信」。

---

## 5. 信任模型：`--public-key` / `--allowed-keys` / `--require-signature`

**核心原则**：签名文件内嵌的 `publicKey` 只用于自洽性检查（`signature.valid`）；**信任只来自调用方显式提供的信任根**。

| 调用 | `signature.valid` | `signature.trusted` | 结果 |
|---|---|---|---|
| 仅 `--signature`（无信任根） | — | — | **用法错误 exit 2**（不拿内嵌 key 充当身份） |
| `--signature` + `--public-key K`，内嵌 key == K 且验签通过 | true | true | `ok`（若 integrity valid） |
| `--signature` + `--public-key K`，内嵌 key ≠ K | 可能 true（在它内嵌 key 下自洽） | **false** | exit 1；error：`does not match --public-key (untrusted)` |
| `--signature` + `--allowed-keys`，内嵌 key 在白名单且验签通过 | true | true | `ok`（若 integrity valid） |
| `--signature` + `--allowed-keys`，内嵌 key 不在白名单 | 可能 true | **false** | exit 1；error：`not listed in --allowed-keys (untrusted)` |
| 同时 `--public-key K` + `--allowed-keys` | — | **AND**：K 必须等于内嵌 key 且 K 必须在白名单 | 任一不满足 → `trusted=false`、exit 1；两者都满足 → `trustSource="explicit-public-key+allowed-keys"` |
| `--require-signature` + 信任根，无 `--signature` | — | — | exit 1；`required signature missing`（hash 仍可 valid） |
| 无 `--signature`、无 `--require-signature`（即使带信任根？） | — | — | 带信任根但无 `--signature`/`--require-signature` → **用法错误 exit 2**；都不带 → integrity-only |

- **`--public-key`**：单个显式公钥。接受 keygen 公钥 JSON（`autoatlas.ed25519_public_key`，或最小 `{"publicKey":"<64hex>"}`；若含 `algorithm`/`schemaVersion`/`keyId` 必须自洽）或直接 64 hex（大小写均可）。**私钥 JSON 被拒绝（exit 2）**。
- **`--allowed-keys`**：公钥白名单（格式 §6）。一个签名只有在它的内嵌 key 的 `publicKey`/`keyId` 对应到白名单中的同一把 key、且 Ed25519 在该 key 下验证通过时才 trusted。
- **AND**：两个都给出时两者都必须满足（显式公钥必须就是白名单中的那把签名 key）。没有一个覆盖另一个的说法。
- **白名单只表示「调用方预先信任了这些公钥」**：它不解决这些 key 从哪来、属于谁、是否应被信任、是否被撤销；不提供身份、时间或透明日志。
- 若攻击者能同时替换 proof、signature 和你的信任根文件（或你给了攻击者的 key），验证当然会通过——信任根必须来自你信任的渠道（见 §10）。

---

## 6. `--allowed-keys` 格式

**标准格式**（推荐；也是 fixture 使用/测试的格式）：

```json
{
  "schema": "autoatlas.trusted_public_keys",
  "schemaVersion": "1",
  "keys": [
    {
      "schema": "autoatlas.ed25519_public_key",
      "schemaVersion": "1",
      "algorithm": "ed25519",
      "publicKey": "<64 hex>",
      "keyId": "sha256:<64 hex>"
    }
  ]
}
```

- 顶层：对象；`schema == "autoatlas.trusted_public_keys"`；`schemaVersion == "1"`；`keys` 为**非空**数组。
- 每个 entry：对象；`schema == "autoatlas.ed25519_public_key"`；`schemaVersion == "1"`；`algorithm == "ed25519"`；
  `publicKey` 为 64 hex；`keyId == "sha256:" + sha256(32 raw public-key bytes)`（必须等于按 publicKey 重算的值）；
  不能含 `privateKey` 字段；同一 `keyId` 不能重复。
- **裸数组**也接受：`[ <entry>, … ]`（entry 仍按上面严格校验）。文档以标准对象格式为主。
- 对白名单**严格校验**：任何坏条目/坏 JSON/空名单/重复 key/私钥形状 → **exit 2**（fail-closed 的配置错误；不会当成「无信任根」继续）。
- `keyId` 计算：`"sha256:" + hex(sha256(raw 32 public-key bytes))`；不是对 hex 字符串求 sha256。可用 `atlas proof keygen` 产出的 `.pub.json` 直接作为 `keys[]` 的条目（字段完全一致），见 fixture 的 `allowed-keys.json`。

---

## 7. `--json` 报告

样例（fixture + `--allowed-keys`，字段顺序按实际输出；`note` 为固定长字符串，这里缩写）：

```json
{
  "ok": true,
  "verifier": "autoatlas-node-verify-proof",
  "verifierVersion": "1",
  "mode": "signed-trusted",
  "integrity": "valid",
  "hashMatches": true,
  "proofHash": "6211d0e8ffec4370ced720fe7de79a1dedc3b886dded727d9591b0a79cbce636",
  "computedProofHash": "6211d0e8ffec4370ced720fe7de79a1dedc3b886dded727d9591b0a79cbce636",
  "requiredSignature": false,
  "trust": "allowed-keys",
  "signature": {
    "present": true,
    "valid": true,
    "trusted": true,
    "algorithm": "ed25519",
    "keyId": "sha256:ccfeacc278624ae5e0ab528897e13fd51fbcdb0d8b3656f0d1f43d7bf9fabe54",
    "publicKey": "bb7b8f16ae752028ed715279f5a56482f0a438d5b1382354958b1a3666bb57ba",
    "proofHash": "6211d0e8ffec4370ced720fe7de79a1dedc3b886dded727d9591b0a79cbce636",
    "matchesProofHash": true,
    "trustSource": "allowed-keys",
    "source": "signature-file",
    "errors": []
  },
  "errors": [],
  "note": "Independent offline verifier (Node.js standard library): …"
}
```

| 字段 | 含义 |
|---|---|
| `ok` | 整体结论；与退出码一致（`true`↔0，`false`↔1） |
| `verifier` / `verifierVersion` | 固定 `autoatlas-node-verify-proof` / `"1"` |
| `mode` | `signed-trusted` / `signed-untrusted` / `integrity-only`（§4） |
| `integrity` | `"valid"` / `"invalid"`（canonical proofHash + 基本 shape） |
| `hashMatches` | 存储的 `proofHash` 格式合法且等于重算值 |
| `proofHash` | proof 里存储的 `proofHash`（字符串）或 `null`（缺失/非字符串） |
| `computedProofHash` | Node 独立重算的 canonical sha256，或 `null`（无法 canonicalize/非对象） |
| `requiredSignature` | 是否给了 `--require-signature` |
| `trust` | 配置的信任策略：`explicit-public-key` / `allowed-keys` / `explicit-public-key+allowed-keys`；无信任根时 `untrusted-integrity-only` |
| `signature` | 没有 `--signature` 时为 `null`；否则见下 |
| `errors` | 字符串数组：integrity 错误 + `signature: …` 前缀的签名错误（含 untrusted 说明） |
| `note` | 固定提示：独立离线验证、不重验事实、不建立身份/信任分发/时间等 |

`signature` 块（提供 `--signature` 时）：

| 字段 | 含义 |
|---|---|
| `present` | 恒 `true`（仅当给了 `--signature` 才有该块） |
| `valid` | **自洽性**：doc 格式/字段/与 proofHash 绑定/ Ed25519 在**内嵌 publicKey** 下验证通过（**不含信任**） |
| `trusted` | `valid` 且内嵌 key 满足全部给定信任根（`--public-key` 相等；`--allowed-keys` 在名单；两者 AND） |
| `algorithm` | 固定 `"ed25519"` |
| `keyId` | 由内嵌 `publicKey` 重算的 `sha256:<hex>`（`publicKey` 非法时为 `null`） |
| `publicKey` | 签名文件内嵌的 64-hex 公钥（小写）或 `null` |
| `proofHash` | 签名文件里的 `signature.proofHash`（原样）或 `null` |
| `matchesProofHash` | `signature.proofHash` 是否等于 proof 的 `proofHash`（`null` 表示无法比较） |
| `trustSource` | 实际满足的信任根：`explicit-public-key` / `allowed-keys` / `explicit-public-key+allowed-keys`；`none` 表示未受信任 |
| `source` | 固定 `"signature-file"`（签名来自 `--signature` 文件，而非 proof 内） |
| `errors` | 该签名的具体错误（格式/绑定/验签/untrusted） |

人类输出：首行 `Proof OK (<mode>) - <proof>` 或 `Proof NOT VERIFIED (<mode>) - <proof>`；随后
`integrity: … | hashMatches: …`、`proofHash: …`、`signature: valid=… trusted=… keyId=… trustSource=…`（无签名时
`signature: none (integrity-only)`）、每条 `- 错误`、`note: …`。失败时 exit 1。

---

## 8. 固定 fixtures 与交叉验证

[`examples/change-proof-verification/`](../examples/change-proof-verification/README.md) 是**真实 Rust 工具生成**的固定测试向量
（不是手写、不是手签）：

| 文件 | 说明 |
|---|---|
| `proof.json` | 真实 `atlas proof` 输出（9077 B）；`proofHash = 6211d0e8ffec4370ced720fe7de79a1dedc3b886dded727d9591b0a79cbce636` |
| `proof.sig.json` | 真实 `atlas proof sign` 输出；`keyId = sha256:ccfeacc278624ae5e0ab528897e13fd51fbcdb0d8b3656f0d1f43d7bf9fabe54` |
| `public-key.json` | 真实 `atlas proof keygen --public-out` 输出（测试专用 key） |
| `allowed-keys.json` | 标准 `autoatlas.trusted_public_keys`，只含上面那把公钥 |

- **测试专用 key，不是信任根**：匹配的私钥从未入库（只在临时目录，生成后丢弃）；不要用这把 key 给真实 proof 签名。
- fixture 的 proof 来自一个合成的小仓库（`change-proof-fixture-repo`、`fixture-run`、fake agent 修一个 JS import cycle）：
  `outcome.verified=true`、`finalVerdict=PASS`、1 个 attempt（before BLOCKED → after PASS）、`changedFiles=[src/b.js]`；
  仅含 repo-relative 路径与摘要，不含用户数据/绝对路径/私钥。
- **双实现交叉验证**（同一 fixture 两边都通过）：
  - Node：`node scripts/verify_proof.mjs examples/change-proof-verification/proof.json --signature examples/change-proof-verification/proof.sig.json --allowed-keys examples/change-proof-verification/allowed-keys.json` → exit 0，`signed-trusted`。
  - Rust：`atlas proof verify examples/change-proof-verification/proof.json --signature examples/change-proof-verification/proof.sig.json --public-key examples/change-proof-verification/public-key.json --json` → exit 0，`valid:true`、`signature.verified:true`。
  - Node 的 `computedProofHash` 与 Rust 写入 fixture 的 `proofHash`（及测试常量）相同；`signature.message` 与 `domain||raw32(proofHash)` 的 hex 相同。
- **自测**：`node scripts/test_verify_proof.mjs`（Node 标准库 only，不跑 cargo、不联网）用 fixtures + 临时变异副本覆盖：
  合法 `--allowed-keys` / `--public-key` 文件 / 64hex / 两者 AND；integrity-only；`--require-signature` 缺签名 / 满足 / 无信任根；
  篡改 proof body / proofHash / kind / schemaVersion；篡改签名字节 / proofHash / message / keyId / schema；重算 proofHash 的 reseal 篡改（integrity 过但旧签名绑定失败）；
  错公钥/不受信任允许名单（`valid=true, trusted=false` → exit1）；攻击者用自己 key 签同一 proofHash（除非该 key 被调用方加入 allowlist，否则 untrusted）；坏 allowlist / 私钥文档 / 坏公钥配置 → exit2；
  用法错误 exit2；`--flag=value`、裸数组 allowlist、最小 `{publicKey}` 等便捷格式；`--help`；canonical JSON 单元断言（key 排序、UTF-8 非 BMP 排序、f64 `1800.0`、非整数拒绝）。
  当前 fixture 下：**281 assertions passed, 0 failed**。
- CI：`.github/workflows/ci.yml` 的 `docs-check` job 在 `python3 scripts/check_docs.py` 之后增加一步
  `node scripts/test_verify_proof.mjs`（仅此一步，不改其它 job/逻辑；ubuntu-latest 自带 Node）。

---

## 9. 与 Rust `atlas proof verify` 的关系与差异

| 维度 | Rust `atlas proof verify` | Node `scripts/verify_proof.mjs` |
|---|---|---|
| 语言 / 密码库 | Rust · `sha2` + `ed25519-dalek` | JavaScript · `node:crypto`（OpenSSL） |
| canonical `proofHash` 重算 | ✅ | ✅（独立实现） |
| 全量 schema / 内部一致性（`basis` / `verified` 推导 / 计数 / gaps 等） | ✅ | ❌ 仅基本 shape（不重验语义） |
| Ed25519 签名验证 | ✅ 显式 `--public-key`（JSON 文件或 64hex） | ✅ JSON 文件或 64hex；也支持 `--allowed-keys` |
| 公钥白名单信任策略 | ❌（仅显式 `--public-key`） | ✅ `--allowed-keys`；与 `--public-key` AND |
| `--require-signature` | ❌ | ✅ |
| 坏 JSON 的退出码 | proof 坏 JSON → **1**（invalid） | proof/signature 坏 JSON → **2**（输入解析错误） |
| 读仓库 / artifacts / 重跑 | ❌ | ❌ |
| 信任判断 | 调用方显式给的 key 才算 | 仅 `--public-key` / `--allowed-keys`；内嵌 key 不算（只用于 `valid` 自洽检查） |

两者互补：**Rust CLI** 做完整语义自检 + 签名；**Node 验证器** 做独立 canonical 重算 + 独立 Ed25519/OpenSSL 验签 + 白名单信任策略。
推荐：拿到 proof 先跑两者（至少 Node 的 `--allowed-keys` 路径），它们都能过再考虑「这份已记录结果由一把你信任的 key 签过名」。
注意两者都不重验事实（§10）。

---

## 10. 限制与仍未解决（不要夸大）

- **不是「G-03 已解决」**：本工具只实现独立的 hash / 签名 / 白名单判定。公钥如何被分发与信任、身份绑定、撤销/轮换、多签、透明日志、
  可信时间戳、第三方独立审计仍**未做**；`--allowed-keys` 只是「调用方预先信任了这些 key」，不解决 key 的来源/归属/撤销。
- **不重验事实**：不运行 agent/命令/评估，不读仓库，不重算 artifacts，也不检查 `artifacts[].sha256` 是否与磁盘一致；
  不判断 `verified` 是否合理（那是 Rust 语义自检与原始 runner 的事）。签名只证明持有对应私钥者对 `proofHash` 签过名。
- **不是完整 schema 校验器**：Node 侧只做基本 shape（object / kind / schemaVersion / hashAlgorithm 若存在 / proofHash 格式）与 hash；
  缺字段/语义不一致可能仅被 Rust `atlas proof verify` 抓到（若攻击者连 hash 一起重算且你只跑 Node，可能漏检）。
  **推荐同时跑 Rust 的完整检查**（§9）。
- **schema v1 only**：canonical JSON 规则按当前 `autoatlas.change_proof` v1 实现；未来新增字段/改 schema 必须升级本验证器与 fixtures。
  它不是独立发布的官方规范，而是照当前 Rust 代码与 fixtures 实现的第二实现（fixtures 是共同的交叉验证锚点）。
- **数字支持有边界**：`JSON.parse` 不保留数字原始 lexeme。本实现只对 schema v1 的 proof 精确：整数在 JS 安全整数内；唯一的 f64
  `changes.budget.maxTotalSeconds` 用 serde_json 风格格式化（整数值 float 补 `.0`，非整数走普通十进制范围）；其它非整数、
  超范围/指数级浮点、NaN/Infinity 明确报错（exit 1 的 integrity invalid）。手写把该 f64 字段写成整数形式（如 `1800` 而非 `1800.0`）
  的 proof 可能与 Rust 的哈希不同（Rust 对整数与 f64 的打印不同）——请用 Rust 工具生成的 proof。
- **依赖 Node / OpenSSL**：Ed25519 与 sha256 由 Node 的 `node:crypto` 提供；不自己做曲线实现，信任 Node/OpenSSL 的正确性；
  没有 HSM、密钥保护或侧信道防护。Node >= 18。
- **不自证身份/时间**：`signature.valid=true` 只是自洽；`signature.trusted=true` 只是「符合你给的信任根」。若验证器输入被
  整体替换（proof + sig + allowlist），它仍可能通过；公钥必须来自可信渠道。私钥泄露 = 可以任意签。无时间戳/透明日志。
- **不防 proof 内容里的恶意数据**：只做 JSON 解析与纯数据比较/crypto，**不执行** proof/signature/allowlist 里的任何字符串/代码；
  但极端大文件/恶意 JSON 的 DoS 未专门防护（本地工具，离线运行，不联网）。

---

## 11. 变更记录

- 新增 `scripts/verify_proof.mjs`（Node 标准库独立验证器）、`scripts/test_verify_proof.mjs`（281 assertions）、
  `examples/change-proof-verification/`（Rust 真实生成/签名的 fixtures，测试专用 key，无私钥）。
- 新增本文档与英文版；`docs/CHANGE_PROOF.md` / `docs/en/CHANGE_PROOF.md` §9 增加指向本文档的链接与独立验证器说明。
- `.github/workflows/ci.yml` 的 `docs-check` job 追加 `node scripts/test_verify_proof.mjs` 一步。
