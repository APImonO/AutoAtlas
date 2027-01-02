# 短帖 / 动态文案

> 按平台规则使用；不要刷屏/群发；链接看平台是否允许。

## X / Mastodon / Bluesky（英文，≤ 280）

AutoAtlas v0.3.0-preview is out.

A Rust, language-agnostic trust layer for AI code changes:
`atlas audit .` → verdict; `atlas badge` → shareable SVG; `atlas gate` → CI.
Strict mode: missing required evidence = UNKNOWN, not PASS.
`atlas rewrite` wraps YOUR agent, then re-verifies — Trust Guard blocks policy tampering.

Preview, Windows x64, unsigned. No built-in LLM; real agents not tested. Repo CI's three jobs pass on hosted Linux + Windows; Guardian/consumer Action not tested there. Apache-2.0.

Source: github.com/APImonO/AutoAtlas
Downloads: github.com/APImonO/AutoAtlas-releases/releases

## X / 微博 / 朋友圈 / 技术群（中文短版）

AutoAtlas v0.3.0-preview 开源了：Rust 写的语言无关「AI 改代码信任层」。

`atlas audit .` 一条命令给 verdict；`atlas badge` 出确定性 SVG；`atlas gate --run-commands` 进 CI；strict 模式下 required 证据缺失 = UNKNOWN，而不是假 PASS。
还有 agent-agnostic 的 `atlas rewrite` + Trust Guard（改门禁/越界/超预算都不算通过）、中/英双语 Studio（浏览器 Lite 3.5MB / 桌面可选）、MCP 10 工具、atlas link。

诚实边界：Windows 预览、未签名、无内置 LLM、真实 agent 与 MCP 客户端未实测；本仓库 CI 三 job 已在 GitHub-hosted Linux+Windows 通过，但 Guardian / 消费方 Action 未在托管 runner 实测；291 本地测试。Apache-2.0。

源码：github.com/APImonO/AutoAtlas
下载：github.com/APImonO/AutoAtlas-releases/releases

## B 站动态 / 小红书（更口语，≤ 500 字）

AI 写代码越来越快，但「它说改好了」和「真的能合并」之间还差一层证据。
我做了 AutoAtlas（开源，Rust）：一条命令 `atlas audit .` 看 verdict；`atlas badge` 生成徽章；`atlas gate` 当 CI 门禁。
strict 模式下，required 测试没跑 = UNKNOWN，不会假装 PASS；`atlas rewrite` 可以接你自己的 coding agent，改完自动重验，改门禁/越界/超预算会被 Trust Guard 拒掉。
还有中/英双语 Studio（浏览器，Lite 安装约 3.5MB；三步骤审批）、MCP 工具、给 Bot PR 加门禁的 Guardian 模板。
现在只是 Windows 预览，没内置 LLM、未签名；真实 agent 和 MCP 客户端还没实测（本仓库 CI 三 job 已在 hosted Linux+Windows 通过，Guardian / 消费方 Action 未在托管 runner 实测），291 个本地测试。可一键安装 Lite（约 3.5MB）；自动更新默认关闭、显式 `-AutoUpdate` 才登记每日任务。
Apache-2.0。源码 GitHub：APImonO/AutoAtlas；下载：APImonO/AutoAtlas-releases。

## GitHub / 朋友私聊（邀请反馈，不要求 star）

我开源了 AutoAtlas，想请你帮我看一个具体问题：如果你用 coding agent 改这个 repo，你会在 CI 里放哪种 gate？能不能用 5 分钟跑一下 `atlas audit <你的仓库>`，回我一条最烦的误报或最缺的证据？Windows 预览在 github.com/APImonO/AutoAtlas-releases/releases（`-Lite` 约 3.5MB，`atlas studio . --open`）；不想下载也可以 clone 源码 `cargo run --release -- audit .`。现在还是预览：无内置 LLM、真实 agent / MCP 客户端与 Guardian / 消费方 Action 未验证（本仓库 CI 三 job 已在 hosted Linux+Windows 通过）。Apache-2.0。
