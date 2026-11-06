# 52 重开修复合并核对（2026-11-06）

票分支初始 tip：`151e09256aec555bda145f3334dd3c48a28f5bc8`；集成初始 tip：`95df95870f363b1c348164dd87551ea9200c5cc9`。两树初始干净。按简报在票树 `git merge --no-ff --no-commit codex/p1-remaining`，无文本冲突；合并提交为 `9eaa8e8b48bdb5e59ee733e25fc5b5029334a7f0`。author／committer 为 Codex，未添加 Co-Authored-By，提交签名关闭。

52 的产品差异只有 `project_files/tests.rs`。集成侧 50／51／58 的代码、票据及 sweep 归档共 2,174 条路径按原字节保留，见 `merge-invariants.json`。无协议、迁移或共享接口变更；没有调整任何迁移序号。README／SYNC 保持集成版本；52 票据保持票分支原文与 open，merger 没有修改任何票据状态。

## 变异证据复核与适用性

复用 `../../sweep-fix-2026-11-06/checks/final/` 的不可变原始回执与单点 diff；本轮未重新施加源码变异。正式 `pnpm check:evidence compare` 逐项重新核验 11 组原始产物哈希、同参数基线、变更输入、指定失败目标和诊断，结果为 9 KILLED／2 SURVIVED／0 INVALID。8 个原始有效存活均被杀，另 1 个原 KILLED 抽样有效；不是全杀。基线记录的全部 6 个输入哈希与合并后源文件一致，见 `evidence-applicability.json`。合并后的存储／缓冲依赖另由本轮定向检查和全量 hook 覆盖。

| 项目 | 核对到的真实失败 | 新复核报告 |
| --- | --- | --- |
| m2 同名兄弟目录 | `src/gen` 的 ignored 标记丢失，而不是编译或超时 | `m2-sibling-visible-recheck.json` |
| m3 上级忽略 | 隔离子测试将 `parent-only.txt` 误标 ignored；失败被同一父测试正确报告 | `m3-parent-ignore-recheck.json` |
| m4 全局忽略 | 隔离子测试将 `global-only.txt` 误标 ignored；父测试诊断归属正确 | `m4-global-ignore-recheck.json` |
| m5 `.ignore` 开关 | QuickOpen／默认搜索错误出现 `private/note.txt` | `m5-ignore-toggle-recheck.json` |
| m6 Git exclude 开关 | QuickOpen／默认搜索错误出现 `local-only.txt` | `m6-exclude-toggle-recheck.json` |
| m7 恰满文件上限 | 两文件／limit 2 被误报 truncated，首个失败直接对应重开问题 | `m7-exact-file-limit-recheck.json` |
| m8 自然排序 | `0.txt` 错排在 `.env`／`.gitignore` 前面 | `m8-natural-order-recheck.json` |
| m10 20 MiB 边界 | 实际 20 MiB 文本被错跳，缺少 `exact.txt` 命中 | `m10-exact-edit-limit-recheck.json` |
| m11 原 KILLED 抽样 | visible OR 改 AND 后普通文件／目录全被误标 ignored | `m11-prior-killed-visible-and-recheck.json` |

m11 的来源与原始 `original-sweep-source/checks/b3-52/mutator-project_files.txt` 中 `:398 || -> &&` 的 KILLED 行一致；手工单点 diff 与命名目标的 panic 已核对。既有 old／new／final 回执及中间 INVALID 记录全部原样保留。

## 两个残余的票面判断

1. m1 `unnamed += 1` 改为 `+= 0` 仍 SURVIVED。票 52 的契约是正常 Workspace 文件树及可解释的不可读项目。本机 APFS 对 `ff`／`c080` 两种非法 UTF-8 样本的真实创建均返回 errno 92，合法 U+FFFD 对照成功；该实验只支持本机已测样本的可构造性判断。当前 `MacOs::directory_identity` 接受 apfs／hfs，HFS 未实测，不能推为所有支持平台等价，也不把此项记为已杀。原产品计数防御分支没有删改。证据：既有 `filename-probe.py`／`.json`、`m1-unnamed-recheck.json`。
2. m9 `elapsed >= limit` 改为 `>` 仍 SURVIVED。仅当一次真实 `Instant::elapsed()` 采样恰等于预算时比较结果不同；当前正常入口没有可稳定控制该瞬间的事实。本轮保留原 `>=`；真实入口用例已验证零预算 Time，以及 matches／files 各自停止。不声称数学等价、精确相等预算已覆盖或该变异已杀；不为指标增加私有时钟接缝。证据：既有 `search_stops_at_its_limits_and_says_which_one`、`m9-time-equality-recheck.json`。

未发现需要另改产品才能满足本票五项正常入口验收的实质性开放实现门槛。上述两项仍是明确证据边界，尤其 HFS 的实际可构造性没有验证；协调者需在关闭裁定中保留这些限制。merger 不关闭 52，不把本次局部核对扩大为 P1、Tier A 或所有支持平台验收。

## 本轮检查与首次失败

- 合并后通过正式 evidence 入口运行 `cargo test -p durio-desktop project_files:: -- --color never`：23 passed／1 ignored。ignored 是隔离 HOME helper，父测试另开真实测试二进制并确认 1 passed。回执 `project-files/receipt.json` 记录输入前后未变。
- 合并提交的正常 pre-commit hook 首次完整 PASS：`pnpm check` 包含协议、格式、维护文档、类型、Clippy、TypeScript／脚本及 Rust 测试。desktop TS 320、Gateway 48、脚本夹具 106；Rust desktop 701 passed／16 ignored，其他工作区 Rust suite 全通过。原始输出 `pre-commit.txt`；本轮没有首次失败或重试，没有用后来运行覆盖旧失败。
- `check-summary.json` 与 `mutation-recheck-summary.json` 记录计数。两份收尾进程清单均没有可归属本票树的 PPID 1 进程；未发送清理信号，未碰身份不明进程。`cleanup-candidates.json` 为逐 PID cwd 核对，`cleanup-batched-candidates.json` 为一次批量复核。

本轮只使用合成 Workspace／隔离 HOME 与测试夹具；未打开原生产品，未使用默认开发数据、真实模型、现实 Keychain、签名或 TCC 操作；未推送、未合主线、未清理其他 worktree。既有原生文件操作／导航证据按原交付复用，不补造本轮原生观察。
