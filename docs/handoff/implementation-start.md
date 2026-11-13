# durio macOS 初版：实现起点

2026-11-01 由[初版范围与验收收口（对照原始需求）](../../.scratch/durio-macos-v1/issues/40-scope-and-acceptance-consolidation.md#answer) 交接。实现者先读本文，再按需打开被它指到的票；票的 Answer 只保留现行结论，历史在 git。代码规范遵守 `ub-mode`（First Make it Work → Then Make it Right → Follow Practice）。

## 做什么

macOS 本机单用户的 AI Coding Agent 工作台。13 个 Core 模块的覆盖清单在[票 02](../../.scratch/durio-macos-v1/issues/02-scope-and-stages.md#answer)；Codebase Intelligence 已移出初版，本地模型不接入。

## 技术栈与进程拓扑

- Tauri 2 + Rust/Tokio（宿主）+ React/TypeScript（UI：Tailwind、shadcn/ui、Monaco、xterm.js）+ TypeScript Gateway（随包 Node 运行）。仓库布局与五个平台接缝见[票 21](../../.scratch/durio-macos-v1/issues/21-macos-deployment.md#answer)「仓库与包边界」。
- 进程：Rust 宿主（唯一事实权威、核心库、模型中继、控制通道 hub）；每应用实例一个长驻 TS Gateway（Pi SDK adapter、Codex adapter、Pi RPC adapter、P3 的 LangGraph 编排层、MCP 客户端）；每 Run 一个执行监督器（独立签名 helper，不持凭证）。控制通道＝应用数据区 `run/` 的 Unix socket，一次性 token 校验对端。
- Agent Provider：Pi SDK（控制侧，文件工具经监督器在边界内执行）、Codex App Server（边界内，`danger-full-access` 关沙箱）、Pi RPC（边界内，P3）。LangGraph 只在 P3 做多 Agent 编排。契约见[票 07](../../.scratch/durio-macos-v1/issues/07-agent-gateway.md#answer)。
- 模型服务：OpenDesign 订阅 × OpenAI Responses；所有模型调用经本机模型中继（注入凭证、记录请求与响应，Trace 唯一采集点）。见[票 15](../../.scratch/durio-macos-v1/issues/15-model-services.md#answer)、[票 11](../../.scratch/durio-macos-v1/issues/11-trace-and-usage.md#answer)。
- 隔离：每 Run 一份 Seatbelt profile（deny-default 文件规则＋禁区清单，网络只拒本机与控制 socket），启动时一次自检。见[票 25](../../.scratch/durio-macos-v1/issues/25-isolation-route.md#answer) 与其「实现交接事实」。
- 持久化：应用数据区单一核心库（rusqlite，WAL＋FULL）＋内容寻址 Blob 库；只有宿主打开核心库。见[票 19](../../.scratch/durio-macos-v1/issues/19-storage.md#answer)。
- 构建与签名：只有 Tier A 开发构建（自签名「Durio Dev」、`.dev` identifier）；随包 Node／Codex 经 `bundle.macOS.files` 放 `Contents/Helpers/`。见票 21「签名」与[票 32](../../.scratch/durio-macos-v1/issues/32-bundled-binary-signing-pipeline.md#answer)。
  - 注（2026-11-09）：「Durio Dev」签名按 [ADR 0003](../adr/0003-apple-silicon-only-bundled-runtime-developer-id.md) 2026-11-09 修订改为本机 Apple Development 身份（带 Team ID），重建后 Keychain／TCC 不重弹的要求不变。

## 当前实现起点：P0 已完成，P1 规格已发布

退出条件：你在 durio 里发一句话，Pi 跑了一条命令，你点开能看到那次请求的原文。清单在 [docs/acceptance/stages/p0.md](../acceptance/stages/p0.md)。不带 Seatbelt、签名、审阅 UI、检查点和预算。该路径已在票 46 的真实 Run 中验证：Pi SDK 改写 base URL 经本机中继完成工具往返，未使用 hooks 备选；证据范围限当时模型、版本与开发模式。

实现规格已发布为[本地票 42：P0 骨架](../../.scratch/durio-macos-v1/issues/42-p0-skeleton.md)（`ready-for-agent`），含原型 33 假上游的复用范围与真实调用验收要求。

P0 子票 43–46 已本地接受关闭，父规格票 42 按约定保持开放。当前已提交起点为 `ea2f5b47`；[本地票 47：P1 创建并运行](../../.scratch/durio-macos-v1/issues/47-p1-create-and-run.md)已发布，汇总基线能力、P1 差距与既有 18 行验收映射，供后续拆票和实施。P1 产品尚未实现或验收；本次规格发布未开始实现。

## 之后的阶段

- P1 创建并运行（18 行）：[stages/p1.md](../acceptance/stages/p1.md)。
- P2 日常开发：[stages/p2.md](../acceptance/stages/p2.md)；Git 操作面按[票 41](../../.scratch/durio-macos-v1/issues/41-git-operations-surface.md#answer)（2026-11-14 解决）已补行。
- P3 协作与评测：[stages/p3.md](../acceptance/stages/p3.md)；开始前先做 LangGraph 最小图原型票。
- P4 完整初版验收：[stages/p4.md](../acceptance/stages/p4.md)；5 个观察值在 [budgets.md](../acceptance/budgets.md)。
- 支持矩阵（平台、Provider 与入口、模型服务路径）：[support-matrix.md](../acceptance/support-matrix.md)。

## 每个契约在哪张票

| 主题                                                                                      | 票                             |
| ----------------------------------------------------------------------------------------- | ------------------------------ |
| 领域身份（Project／Workspace／Session／Task／Turn／Run／ModelRequest／Attempt／ToolCall） | 03；术语在根目录 `GLOSSARY.md` |
| Gateway 命令与事件、准入、Provider 切换                                                   | 07                             |
| 权限、授权生命周期、凭证脱敏、审计                                                        | 08                             |
| 文件改动审阅、检查点与回退                                                                | 09                             |
| 暂停／停止／恢复、终端、后台作业                                                          | 10                             |
| Trace、用量、费用、导出与清除                                                             | 11                             |
| Verification                                                                              | 12                             |
| Evals                                                                                     | 13                             |
| 多 Agent 与 LangGraph 编排层                                                              | 14（＋40 Q11）                 |
| 模型服务配置、路由、重试                                                                  | 15                             |
| Skills／MCP／命令工具                                                                     | 16                             |
| 项目记忆                                                                                  | 18                             |
| 持久化                                                                                    | 19                             |
| 交互语言（两轮原型，`prototypes/20-*`、`28-*` 的 demo）                                   | 20、28                         |
| 部署、启动序列、日志、诊断包、签名                                                        | 21、32                         |
| 工作台（打开、编辑器、搜索、审阅入口）                                                    | 22                             |
| 验收契约                                                                                  | 23、`docs/acceptance/`         |
| 隔离                                                                                      | 25、ADR 0002                   |
| WebView 事实（Monaco worker、persisted-scope、TCC、FSEvents）                             | 30                             |

各票末尾的「默认值」段是实现默认值（超时、容量、保留期），不是验收项。

## 已知待验证项

- P0 的 Pi SDK 模型调用经中继已验证；P1 的真实项目闭环、受控文件工具、生命周期恢复与 Tier A 构建仍需按票 47／P1 清单实施验收。
- Codex 原生文件工具、Pi RPC、终端会话、MCP stdio、命令工具在边界内的行为（实现期）。
- Node 只带 `allow-jit` 时 Gateway 与 Pi RPC 是否可用；自签名下 `.node` 的 library validation（P1）。
- LangGraph 编排层的派发、整合、中断恢复（P3 原型票）。
- pnpm（含 12 的 `/private/tmp` 锁目录字面授权）与 npm 在边界内（实现期）。

## 不在初版

对外分发（Developer ID、公证、updater）、受控出口与内网阻止、别名检测与按 inode 强制、无障碍验收、容量与负载剖面、Evals 统计门槛、本地模型、Codebase Intelligence、Windows／Linux、团队协作。完整清单见地图 Out of scope。
