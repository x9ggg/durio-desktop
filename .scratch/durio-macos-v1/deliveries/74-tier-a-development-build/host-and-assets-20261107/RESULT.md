# 74 Host 与资源校验本地交付

产品提交 `6196eec058d79688932c6bd025ef4dfe64aad870`，tree `b52f01ad9578f4f9c12c41d406ba4357249b4316`。工作分支 `codex/p1-74-host-and-assets`。该次完整门槛基于 66 来源 `63cd55a56b321e2e5edddf9be60939647f5d225a`，其产品字节与当前 INT `1e862b6e7b34fdd31240e2196012127021284a0c` 相同。[正常 hook 绑定](normal-hook-2/binding.json)

- 主窗口在取得数据区独占权后创建。已运行的实例接收并聚焦原窗口，转交路径仍经 Workspace 入口核对。Tauri setup 前收到的路径和系统目录面板期间收到的路径均排队。
- 宿主依次打开数据区、执行隔离自检、等待 Gateway 首次握手结果及核对登记工具链。74-A 保留 5 秒单次握手上限和 1／2／4 秒的三次退避，实际子进程组尚未确认收束时停止。界面逐步报告结果，隔离／Gateway／工具链降级时仍可浏览历史。
- 本机日志按进程类别轮转。结构化凭证字段及宿主已知值在写入与导出时脱敏。导出经系统保存面板选择目标，单个 JSON Lines 文件包含启动事实、版本、平台矩阵命中与最近 3 天的日志，总量至多 20 MiB。目标已存在时保留原文件。panic 钩子记录源位置，异常终止沿用已在启动时写入的退出标记。
- Tier A staging 及 verify 复用入口资源解析，核对实际 HTML 引用的主模块／样式／预加载与文件清单，并将 staged 运行时逐文件核对仓库固定来源。

## 检查

| 入口 | 实际结果 |
| --- | --- |
| [资源 RED](assets-red/receipt.json)／[初版 GREEN](assets-green/receipt.json) | 3 项业务失败，修复后通过 |
| [Host RED](host-red/receipt.json)／[首轮 GREEN](host-green/receipt.json) | 6 项业务失败，随后 12 项通过 |
| [五步视图](startup-view-green/receipt.json)与[早到路径](forwarded-folder-green/receipt.json) | 既有视图行为及提前到达的打开路径通过 |
| [接续定向](host-resume-green-2/receipt.json) | 7 项通过。包含独立子进程、诊断导出和 74-A |
| [正常产品 hook](normal-hook-2/binding.json) | `pnpm check` exit 0。前端 416，Gateway 48，夹具 135，Rust 1064 通过、26 ignored，0 失败 |

[首编 E0308](host-resume-green-1/receipt.json) 与[首个 hook 的 Clippy 失败](normal-hook-1/stderr.txt) 原样保留。第二轮实际执行的宿主与监督器已绑定其编译器来源及平台链接库，并核对不含旧 q1 账户标记。归档绑定的前两版只读解析先后遗漏 Cargo 的 `Running unittests` 格式和首轮编译已成功生成的实际平台库，原脚本保留。最终读取同一组既有原件，未再次运行检查。

复用旧资源与前端质量材料的原范围。资源变异曾受磁盘空间影响，中断、无效和未执行的轮次均保留。接续按用户最新要求以关键风险的定向回归和仓库必需的产品门槛为准。新 Rust 路径没有另起全量变异。

## 原生停点

74 保持 open。当前成果可以进入独立整合与受影响复审。实际双击候选、原生二次启动聚焦、稳定签名重建及 Keychain／TCC 仍待具体候选和相应执行窗口。单实例启动早于界面，数据区无法取得或转交 socket 失败时，当前实现会在进程错误输出给出原因。诊断包的系统保存面板和既有 51／63 的真实 WebView 长 IPC 均待原生验证。

[APP-BUNDLE](APP-BUNDLE.md)记录未签名产品包和 51／63 独立无凭证测试壳的构建条件。此次检查没有形成或启动新的 `.app`。

2026-11-08 后续完成无数据区独占权时的可见诊断与元数据导出。保留上方首个交付的实际限制，最新产品与组合验证见[后续结果](blocked-startup-20261108/RESULT.md)。
