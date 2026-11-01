# 支持矩阵

只列实测或已由决策票裁定的取值。取值：准入／待验证／拒绝／不支持／已知不兼容／未验证。每格须附证据指针、实测日期与被测版本；「裁定」表示由决策票确定、尚无实测，实测后替换为实际证据。未实测的取值一律「未验证」，产品内对应入口显示同样状态；不列理论兼容。首版来源：质量票 23 Answer（2026-11-01）。

## ① 平台

| 维度 | 取值 | 证据 | 日期 | 被测版本 |
| --- | --- | --- | --- | --- |
| CPU 架构 arm64 | 准入（唯一取值） | 票 21 裁定；原型 29／30／33 在本机实测 | 2026-10-31 | 原型，非产品构建 |
| x86_64／universal | 不支持 | 票 21 裁定 | 2026-10-31 | — |
| macOS 27.2 | 准入 | 原型 29／30／33 实测 | 2026-11-01 | 原型，非产品构建 |
| macOS 27.x 其他小版本 | 未验证（上线前重跑自检与套件） | 票 21／25 裁定 | — | — |
| macOS < 27 | 不支持（构建下限 27.0） | 票 21 裁定 | — | — |
| 参考机 | MacBookPro18,1、M1 Pro（8P＋2E）、32 GB、APFS 494 GB | 票 23 裁定 | 2026-11-01 | — |
| 最低配置 Apple silicon、8 GB | 未验证（只声明，不列为支持） | 票 23 裁定 | — | — |

## ② Provider adapter × 布局 × 入口

取值表以票 33 Answer 的取值表为准，原样转录；实现期按证据逐格更新。

| adapter × 布局 | 入口 | 取值 | 证据 |
| --- | --- | --- | --- |
| Pi SDK（控制侧） | bash／read／write／edit／ls；替换的 grep／find | 准入（原型证据） | 原型 33 组 4／5 |
| Pi RPC（边界内） | 全部 | 待验证 | 票 33 |
| Codex（边界内） | `command/exec`、`thread/shellCommand`、`turn/start`（externalSandbox）及边界内布局与认证 | 准入（原型证据） | 原型 33 组 4／5 |
| Codex 原生文件工具 | 全部 | 待验证 | 票 33 |
| 宿主库路径 | — | 待验证 | 票 33 |
| Pi 模型调用经中继；OpenDesign 订阅认证经中继 | — | 待验证 | 票 33 |
| 终端会话／MCP stdio／命令工具 | — | 待验证 | 票 33 |
| SOCKS5 入口；`git` over ssh | — | 待验证 | 票 33 |
| Durio Dev／Developer ID 签名轮 | — | 待验证 | 票 33 |
| 已知残余：边界外主体植入的 hardlink 别名（Workspace、只读工具链、durio.app） | — | 已知残余，初版定稿（一级禁区按 inode 集合检测、移除并停止 Run；二级披露；无按 inode 强制层，E′ 已出范围） | 票 25 第二次、第三次修订 |

## ③ 执行卷（已撤销）

2026-11-01 路线票第二次修订撤销本维度：Workspace 留在原文件系统，产品不要求也不管理任何执行卷或镜像，不区分「同卷」与否。原型 33 在 V2 镜像上取得的 Seatbelt、受控出口、Provider 与撤销证据继续有效，仅 EXDEV 与挂载身份断言不再适用。脚注：用户自行把项目放在不含一级禁区的独立 APFS 卷上即可构造性关闭 hardlink 别名，产品不识别、不列状态。

| 取值项 | 取值 | 证据 |
| --- | --- | --- |
| 执行卷（V1／V2／V3）、同卷 Workspace | 不适用（维度撤销） | 票 25 第二次修订、票 39 |

## ④ 项目工具链

| 工具链 | 取值 | 证据 |
| --- | --- | --- |
| npm | 准入 | 原型 33 组 1 |
| pnpm（≤ 11 与 12） | 待验证（实现期；12 依赖 `/private/tmp/pnpm-store-operation-locks-<uid>` 字面授权） | 票 25 第二次修订；原型 33 §1.4 |
| yarn | 未验证 | — |
| Node 版本范围（项目工具链） | 待验证 | — |

## ⑤ Workspace 所在文件系统

| 文件系统 | 取值 | 证据 |
| --- | --- | --- |
| APFS | 准入 | 原型 30（递归监听、500／5000 文件突发不丢） |
| exFAT（镜像） | 准入，需过滤 `._*` 伴随事件 | 原型 30 |
| SMB／AFP 网络卷、外接卷 | 未验证 | 原型 30 未测 |

## ⑥ 语言

2026-11-01：Codebase Intelligence 模块整体移出初版（票 02 范围修订、票 38），本节文本命中／语法符号／已解析引用的全部条目删除；历史取值见票 17 与票 37。编辑器本地语言能力见 ⑦ 与票 22。

## ⑦ 编辑器文件类型

| 类型 | 取值 | 证据 |
| --- | --- | --- |
| UTF-8（含 BOM）、UTF-16 BOM | 准入（裁定） | 票 22 |
| 无法可靠解码 | 只读并提示外部应用 | 票 22 |
| LF／CRLF | 准入，保存保留 | 票 22 |
| 大文件 ≥ 20 MB 或 ≥ 300K 行或单行 ≥ 20,000 字符 | 只读纯文本（P1 在 WebView 实测） | 票 22／23 |
| ≥ 100 MB | 不打开，提示外部应用 | 票 23 |
| 二进制 | 信息卡 | 票 22 |
| 图片 | 内嵌预览 | 票 22 |
| symlink（目标在 Workspace 外） | 只读 | 票 22 |

## ⑧ 文件恢复对象

| 对象 | 取值 | 证据 |
| --- | --- | --- |
| 普通文件内容与可执行位 | 准入（裁定） | 票 09／23 |
| mtime | 尽力恢复，记观察 | 票 23 |
| symlink | 按链接本身恢复（不跟随） | 票 23 |
| 硬链接 | 恢复为独立文件（已知差异，披露） | 票 23 |
| xattr／ACL | 不恢复（已知差异） | 票 23 |
| socket／fifo／device | 不保护，显示缺口 | 票 23 |
| `.git` 内容 | 不进检查点 | 票 09 |
| 二进制 | 完整捕获 | 票 09 |
| 单文件 > 50 MB | 不纳入，显示「未保护（超限）」 | 票 23 |

## ⑨ 模型服务

| 协议 × adapter × 认证 × 模式 | 取值 | 证据 |
| --- | --- | --- |
| OpenAI Responses × OpenDesign 订阅 × 控制侧 Pi SDK | 待验证（用户选定路径，非已通过） | 票 15 |
| OpenAI Responses × OpenDesign 订阅 × 边界内经中继 | 待验证 | 票 15／33 |
| 本地模型 | 不支持（初版范围外） | 票 15 |
| 远端 embedding 服务 | 不支持（初版范围外：代码智能模块移出，票 38 关闭出范围） | 票 02 范围修订、票 38 |

## ⑩ 扩展

| 项 | 取值 | 证据 |
| --- | --- | --- |
| MCP stdio | 待验证 | 票 16 |
| MCP 远端（HTTP／SSE） | 待验证 | 票 16 |
| 技能格式（SKILL.md） | 待验证 | 票 16 |
| 命令工具 | 待验证 | 票 16 |
| Provider 原生 MCP／扩展加载 | 默认关闭，逐版本准入 | 票 16 |

## ⑪ 签名与安装路径

| 项 | 取值 | 证据命令 |
| --- | --- | --- |
| 开发构建（Tier A，Durio Dev，`app.durio.desktop.dev`） | 待验证（P1 起） | `codesign --verify --deep --strict` |
| 发行构建（Tier B，Developer ID＋公证，`app.durio.desktop`） | 待验证（P4） | `codesign --verify --deep --strict`、`codesign -dvv`（`Timestamp=`）、`codesign -d --entitlements :-`、`spctl --assess --type execute`、`xcrun stapler validate`、`notarytool log` |
| DMG 公证与 staple；浏览器下载带 quarantine 首启；updater n−1→n；App Translocation 下更新失败方式 | 待验证（P4） | 见 stages/p4.md |
| 随包二进制交付（票 32）：Node／Codex 预签名经 `bundle.macOS.files` 放 `Contents/Helpers/`，Codex 保留 OpenAI 签名，`.node` 预签放 `Contents/Frameworks/`，Node 只带 `allow-jit` | 待验证（Tier B 预检 → P4） | 见 stages/p4.md 路径 C 行 |
