---
status: accepted
date: 2026-10-31
---

# 原生 Seatbelt 执行边界，而非 macOS 虚拟机

> 2026-11-01 收口修订（[票 40](../../.scratch/durio-macos-v1/issues/40-scope-and-acceptance-consolidation.md#answer) Q8–Q10）：删除受控出口、别名检测与按 inode 强制。本文为现行决议，历史见文末。

durio 的 macOS 初版用按 Run 生成的 Seatbelt profile（经 `/usr/bin/sandbox-exec` 命令行）启动每个项目进程，由不持凭证的执行监督器跟踪与停止进程树。profile 为 deny-default 文件规则加一份禁区清单（应用数据区、凭证库与安全服务、控制 socket、HOME 其余部分、其他 Workspace）；网络只拒 loopback 与 Unix socket、其余放行，开发服务器端口按 Run 授予；模型中继使真实凭证不进入边界，并作为 Trace 的唯一采集点；durio 应用本身不启用 App Sandbox。不采用本机 macOS 虚拟机作为初版隔离单位。这样做是因为已定策略要求真实 Workspace 直写、运行项目产物与用户工具链、多 Agent 并行 Run；Seatbelt 也是 Codex CLI 与 Claude Code 在 macOS 上的生产做法。代价是接口已弃用且无公开文档、profile 启动后静态、后代进程回收弱于整机停止，因此以启动自检失败即拒绝执行、支持矩阵只列实测版本、VM 作为后备路线来约束。详细契约见决策票 [macOS 初版采用哪条执行隔离路线及支持矩阵？](../../.scratch/durio-macos-v1/issues/25-isolation-route.md#answer)。

## Considered Options

- **独立 App Sandbox 执行服务（XPC service＋entitlement）**：user-selected entitlement 不允许执行所选目录内程序，`network.client` 无法区分公网与本机。未采用。
- **本机 macOS VM＋virtiofs 共享目录**：整机停止与 guest 隔离更强，但限 Apple silicon、需维护恢复镜像与 guest 内工具链、路径与文件语义待证、共享目录同样暴露 hardlink 别名，且 macOS 许可协议限每台电脑 2 份虚拟实例。未采用，保留为后备路线。
- **Network Extension content filter**：需系统扩展批准与相应签名／provisioning。未采用。
- **受控出口代理（HTTP CONNECT／SOCKS5、DNS fail-closed、按解析后地址拒私网段）**：2026-10-31 首版采用，2026-11-01 收口删除。初版用户只有本人，内网阻止的收益不抵一整套代理、DNS 策略与每 Run 端口归属的复杂度；Seatbelt 自身可拒 loopback。将来需要内网阻止时再加。
- **执行卷与按 inode 强制（E′ `es_new_descendants_client`、uid 分离、FSKit）**：原型 29 证明 Workspace 内由外部植入的 hardlink 可读写禁区同一 inode 后曾采用执行卷并撤销，E′ 放弃；边界外主体植入的别名为已知残余，这些主体本来就能读禁区。

## Consequences

- profile 静态：授权扩大对新命令即时生效、长进程需重启；收窄只能重启或撤销。
- 内网、链路本地与多播目的地初版放行；只拒 loopback 与控制 socket；不做 DNS 判定。
- 控制侧 Provider（Pi SDK）的文件工具也经监督器在边界内执行；边界内 Provider（Codex App Server、Pi RPC）以 `danger-full-access` 关闭自带沙箱并经模型中继认证，无法经中继的认证方式不准入。
- 宿主对项目仓库的读取只用不执行外部程序的 Git 库；任何 `git` 命令都在边界内运行。
- 边界外主体植入的 hardlink 别名不检测、不阻止（原型 29、`docs/research/shared-inode-isolation-alternatives.md`）。
- 启动自检失败时拒绝对应模式，不退回无边界执行。

## 历史

- 2026-10-31：首版，含受控出口与模型中继，Intel 与 Apple silicon 都在范围（后由票 21 收窄为 arm64）。
- 2026-11-01 第一次修订：原型 29 证明路径授权挡不住外部植入的 hardlink；改为执行卷（全部可写授权路径位于不含一级禁区 inode 的文件系统）＋一级／二级禁区＋别名检测，E′ 并行申请；原型 33 在 V2 稀疏镜像上通过。
- 2026-11-01 第二次修订：撤销执行卷（项目须搬进镜像的产品代价）；外部植入别名改为检测；按 inode 强制交 E′。
- 2026-11-01 第三次修订：放弃 E′ 与 entitlement 申请。
- 2026-11-01 收口（票 40）：删除受控出口与别名检测；即本文。完整过程见 git 基线 `8f35b97`。
