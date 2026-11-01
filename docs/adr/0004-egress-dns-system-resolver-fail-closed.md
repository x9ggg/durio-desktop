---
status: superseded
date: 2026-11-01
---

# 受控出口用系统解析器解析主机名、按主机名授权并在解析失败时 fail-closed

> 2026-11-01 作废（[票 40](../../.scratch/durio-macos-v1/issues/40-scope-and-acceptance-consolidation.md#answer) Q8）：受控出口整体删除，初版不做 DNS 判定；本文仅作历史记录。

边界内进程只能经受控出口（HTTP CONNECT／SOCKS5）出网，网络授权按主机名与端口表达。我们决定受控出口自己用系统解析器解析主机名并连接，遵从用户的 VPN／代理 DNS 设置；授权判定只看请求携带的主机名与端口；客户端传 IP 字面量时按 IP 授权，默认未授权即拒绝；解析失败或超时一律拒绝并记入 Trace，不退回直连；不内置 DoH 上游，也不对 198.18/15 之类 fake-ip 地址段做特殊放行。这样做是因为授权语义已固定在主机名上，受控出口自行解析就不需要向项目进程放开 UDP 53，也不会绕过用户的网络配置把查询外发到第三方 DoH 服务；原型票 33 使用 DoH 与 198.18/15 放行只是本机 fake-ip TUN 环境下的权宜之计，不能成为产品行为。代价是用户网络里的 DNS 劫持或污染会直接影响放行结果（受控出口只核对主机名，不核对解析到的地址是否「正确」），以及 fake-ip 类环境下 Trace 记录的解析结果是虚拟地址。详细契约见决策票 [各阶段的产品质量预算、支持矩阵与整体验收如何确定？](../../.scratch/durio-macos-v1/issues/23-quality-and-acceptance.md#answer)（GitHub：nineofoursyrup/durio-desktop#23）。

## Considered Options

- **内置 DoH 上游**：绕过用户 VPN／代理 DNS，把全部查询外发到固定第三方，且在 fake-ip 环境下与系统路由冲突。未采用。
- **放开 UDP 53 让项目进程自己解析**：扩大网络出口面，解析结果不经受控出口记录，无法按主机名撤销。未采用。
- **解析失败时退回直连或放行 IP**：违反安全票「不退回无边界执行」与 fail-closed 要求。未采用。

## Consequences

- 验收场景固定：授权域名放行并记录解析结果；未授权域名、IP 字面量、DNS 失败与断网均拒绝且无直连回退；fake-ip 环境与普通环境各跑一遍结果一致。
- 原型 33 的 `lib/doh.mjs` 与 198.18/15 放行不进入产品代码。
