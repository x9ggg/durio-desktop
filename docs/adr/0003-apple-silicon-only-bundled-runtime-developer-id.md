---
status: accepted
date: 2026-10-31
---

# 仅 Apple silicon、随包运行时，初版只做本机开发构建

> 2026-11-01 收口修订（[票 40](../../.scratch/durio-macos-v1/issues/40-scope-and-acceptance-consolidation.md#answer) Q5）：Developer ID、公证与 updater 移出初版。文件名保留原标题中的 developer-id 以维持链接。
>
> 2026-11-09 修订（票 74 的 K2／T1 实测，用户选择「改用 Apple Development（推荐）」）：Tier A 签名身份由自签名「Durio Dev」改为开发者本机现有的 Apple Development 身份（带 Team ID）。标题中的「自签名」随之改为「本机」；文件名仍保留 developer-id 以维持链接，不表示采用 Developer ID。

durio 的 macOS 初版只提供 Apple silicon（arm64）构建，`minimumSystemVersion` 为 macOS 27.0，支持矩阵只列实测的 27.x；随包固定版本的 Node（冻结时的 Active LTS 线）与 Codex CLI，不依赖用户安装的运行时。初版唯一的安装形态是开发构建（Tier A）：以开发者本机登录钥匙串中现有的 Apple Development 身份签名（当前为 SHA-1 `97D3EFB6F2741CE2124928DD9DF16FD00071FA23`，Team ID `4WSZ5T33CY`，2027-08-10 到期），identifier `app.durio.desktop.dev`，本机安装自用，升级＝重新构建安装。随包 Node 与 Codex 预签名后经 `bundle.macOS.files` 放入 `Contents/Helpers/`，Codex 保留 OpenAI 原签名，Node 只带 `allow-jit`；凭证用登录钥匙串 generic password、只由宿主进程访问。详见 [macOS 初版的进程部署、安装更新与平台适配契约如何确定？](../../.scratch/durio-macos-v1/issues/21-macos-deployment.md#answer) 与 [随包 Node／Codex 的逐二进制签名流水线如何落地，登录钥匙串方案是否维持？](../../.scratch/durio-macos-v1/issues/32-bundled-binary-signing-pipeline.md#answer)。

## Considered Options

- **Intel／universal 构建**：无 Intel 机器可验收，Apple 已宣布 macOS 26 为最后支持 Intel 的版本，Node 26 x64 仅 Tier 2。未采用。
- **依赖用户自装 Node**：GUI 应用不继承 shell PATH，版本漂移无法准入。未采用。
- **ad-hoc 签名**：无稳定 designated requirement，Keychain ACL 与 TCC 授权每次重建后重弹。未采用。
- **自签名证书「Durio Dev」（无 Team ID）**：2026-10-31 至 2026-11-09 采用，2026-11-09 改掉。DR 稳定，TCC 按 DR 匹配，重建后不重弹（[T1](../../.scratch/durio-macos-v1/deliveries/k2-t1-2026-11-09/RESULT.md)）；但登录钥匙串条目的 partition list 对没有 Team ID 的签名按 cdhash 记录，重建产物 cdhash 不同，读取宿主自建的凭证条目时重弹 SecurityAgent 提示（[K2 FAIL](../../.scratch/durio-macos-v1/deliveries/k2-t1-2026-11-09/RESULT.md)）。同样条件下只换成带 Team ID 的 Apple Development 身份，重建后 Keychain 与 TCC 都不再重弹（[K2 PASS](../../.scratch/durio-macos-v1/deliveries/k2-appledev-2026-11-09/RESULT.md)、[T1 PASS](../../.scratch/durio-macos-v1/deliveries/t1-appledev-2026-11-09/RESULT.md)），Team ID 是唯一变量；partition list 本身未直接读取。签名过程见 [R3 记录](../../.scratch/durio-macos-v1/deliveries/r3-signing-2026-11-09/README.md)。
- **保留「Durio Dev」并在写入时自定 Keychain ACL／partition**：需要改宿主的钥匙串写入接缝，且仍是无 Team ID 的签名；换身份不改产品代码即可满足验收。未采用。
- **Developer ID＋hardened runtime＋公证＋Tauri updater（Tier B）**：2026-10-31 首版采用，2026-11-01 收口移出初版。初版用户只有本人，不需要分发与自动更新；相关事实（公证检查项、updater 产物、嵌套他队签名能否公证、App Translocation）保留在研究票 31 与票 32 供将来取用。
- **Mac App Store**：应用不启用 App Sandbox。未采用。

## Consequences

- 不能分发给他人；无 Gatekeeper 公证；无自动更新。
- Keychain／TCC 授权因签名身份稳定且带 Team ID 而不重弹：Keychain partition 按 Team ID 匹配（对照实验推断），TCC 按 DR 匹配，两者都不随重建的 cdhash 变化。
- 证书每年需要续签；到期后无法签新构建。续签后须确认叶证书 CN 与 Team ID 不变，否则 DR 改变，Keychain／TCC 需重新授权。
- 签名带有开发者 Apple ID 的标识：DR 锚定 Apple 根与叶证书 CN，CN 含开发者 Apple ID 名称，TeamIdentifier 为开发者的 Team ID。
- 身份只在开发者本机，不导出、不分发、不做公证；更换开发机或身份等同于换签名身份，需要重新授权。
- 新构建首启先做迁移前快照再前向迁移；回滚＝重装旧构建并恢复快照。
- 将来对外分发时另开规划，补 Developer ID、公证、updater 与 Tier B 验收。

## 历史

- 2026-10-31：首版，两级签名（Tier A 自签名、Tier B Developer ID＋公证＋updater）。
- 2026-11-01：票 32 补交付路径 C（预签名经 `bundle.macOS.files`）、Codex 保留原签名、Node 只带 `allow-jit`、登录钥匙串维持。
- 2026-11-01 收口（票 40 Q5）：只做 Tier A；即本文。
- 2026-11-09 修订：Tier A 签名身份由自签名「Durio Dev」改为本机 Apple Development 身份（Team ID `4WSZ5T33CY`）；依据票 74 的 K2／T1 对照实测，用户选择「改用 Apple Development（推荐）」。
