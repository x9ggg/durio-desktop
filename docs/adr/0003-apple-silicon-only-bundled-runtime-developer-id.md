---
status: accepted
date: 2026-10-31
---

# 仅 Apple silicon、随包运行时，初版只做自签名开发构建

> 2026-11-01 收口修订（[票 40](../../.scratch/durio-macos-v1/issues/40-scope-and-acceptance-consolidation.md#answer) Q5）：Developer ID、公证与 updater 移出初版。文件名保留原标题中的 developer-id 以维持链接。

durio 的 macOS 初版只提供 Apple silicon（arm64）构建，`minimumSystemVersion` 为 macOS 27.0，支持矩阵只列实测的 27.x；随包固定版本的 Node（冻结时的 Active LTS 线）与 Codex CLI，不依赖用户安装的运行时。初版唯一的安装形态是开发构建（Tier A）：以稳定的自签名证书「Durio Dev」签名、identifier `app.durio.desktop.dev`，本机安装自用，升级＝重新构建安装。随包 Node 与 Codex 预签名后经 `bundle.macOS.files` 放入 `Contents/Helpers/`，Codex 保留 OpenAI 原签名，Node 只带 `allow-jit`；凭证用登录钥匙串 generic password、只由宿主进程访问。详见 [macOS 初版的进程部署、安装更新与平台适配契约如何确定？](../../.scratch/durio-macos-v1/issues/21-macos-deployment.md#answer) 与 [随包 Node／Codex 的逐二进制签名流水线如何落地，登录钥匙串方案是否维持？](../../.scratch/durio-macos-v1/issues/32-bundled-binary-signing-pipeline.md#answer)。

## Considered Options

- **Intel／universal 构建**：无 Intel 机器可验收，Apple 已宣布 macOS 26 为最后支持 Intel 的版本，Node 26 x64 仅 Tier 2。未采用。
- **依赖用户自装 Node**：GUI 应用不继承 shell PATH，版本漂移无法准入。未采用。
- **ad-hoc 签名**：无稳定 designated requirement，Keychain ACL 与 TCC 授权每次重建后重弹。未采用。
- **Developer ID＋hardened runtime＋公证＋Tauri updater（Tier B）**：2026-10-31 首版采用，2026-11-01 收口移出初版。初版用户只有本人，不需要分发与自动更新；相关事实（公证检查项、updater 产物、嵌套他队签名能否公证、App Translocation）保留在研究票 31 与票 32 供将来取用。
- **Mac App Store**：应用不启用 App Sandbox。未采用。

## Consequences

- 不能分发给他人；无 Gatekeeper 公证；无自动更新。
- Keychain／TCC 授权因签名身份稳定而不重弹。
- 新构建首启先做迁移前快照再前向迁移；回滚＝重装旧构建并恢复快照。
- 将来对外分发时另开规划，补 Developer ID、公证、updater 与 Tier B 验收。

## 历史

- 2026-10-31：首版，两级签名（Tier A 自签名、Tier B Developer ID＋公证＋updater）。
- 2026-11-01：票 32 补交付路径 C（预签名经 `bundle.macOS.files`）、Codex 保留原签名、Node 只带 `allow-jit`、登录钥匙串维持。
- 2026-11-01 收口（票 40 Q5）：只做 Tier A；即本文。
