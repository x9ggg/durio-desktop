# 支持矩阵

只列实测或已由决策票裁定的取值：已验证／未验证／不支持。「裁定」表示由决策票确定、尚无实测；未实测的一律「未验证」，产品内对应入口显示同样状态。来源：票 23（2026-11-01 收口后）、票 25、票 21、票 15。

## ① 平台

| 维度 | 取值 | 证据 |
| --- | --- | --- |
| CPU 架构 arm64 | 唯一取值 | 票 21 裁定；原型 29／30／33 在本机实测 |
| x86_64／universal | 不支持 | 票 21 |
| macOS 27.2 | 已验证（原型，非产品构建） | 原型 29／30／33 |
| macOS 27.x 其他小版本 | 未验证 | 上线前重跑启动自检与 P1 清单 |
| macOS < 27 | 不支持（构建下限 27.0） | 票 21 |

## ② Provider 与入口

| adapter（布局） | 入口 | 取值 | 证据 |
| --- | --- | --- | --- |
| Pi SDK（控制侧） | bash／read／write／edit／ls；替换的 grep／find | 已验证（原型） | 原型 33 组 4／5 |
| Pi SDK | 模型调用经中继 | 已验证（P0，`tauri dev`） | 票 46：2026-11-03 真实 OpenDesign Responses 一次完整 Run（base URL 改写走本机中继），见 [P0 结果](stages/p0.md#结果) |
| Codex App Server（边界内） | `command/exec`、`thread/shellCommand`、`turn/start` 及边界内布局与认证 | 已验证（原型） | 原型 33 组 4／5 |
| Codex | 原生文件工具 | 未验证 | 实现期 |
| Pi RPC（边界内） | 全部 | 未验证 | P3 |
| 终端会话／MCP stdio／命令工具 | 全部 | 未验证 | 实现期 |
| LangGraph 编排层 | 派发、整合、中断恢复 | 未验证 | P3 第一张原型票（票 40 Q11／Q15） |

已知残余：边界外主体植入的 hardlink 别名不检测、不阻止（票 25、ADR 0002）。初版不阻止内网目的地（票 40 Q8）。

## ③ 模型服务路径

| 路径 | 取值 | 证据 |
| --- | --- | --- |
| OpenAI Responses × OpenDesign 订阅 × 控制侧 Pi SDK 经中继 | 已验证（P0，模型 `deepseek-v4.1-flash`，Pi SDK 1.4.0） | 票 46：2026-11-03 一次真实 Run，含工具往返的两次 ModelRequest，见 [P0 结果](stages/p0.md#结果)；其他模型、Codex 路径与非 P0 能力不随之通过 |
| OpenAI Responses × OpenDesign 订阅 × 边界内 Codex 经中继 | 未验证 | 原型 33 组 5 验证了中继认证，真实服务未跑 |
| 本地模型 | 不支持（初版范围外） | 票 15 |
| 远端 embedding 服务 | 不支持（代码智能模块已移出） | 票 38 |
