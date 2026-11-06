# 10 个纯内存变异复核：10 KILLED，恢复通过

最初 4 点 m01–m04 与后续 6 点 m05–m10 全部有效杀死；新增 SURVIVED／INVALID 均为 0。四个精确 scope 各自 baseline PASS、恢复 PASS，共 18 次 cargo test（4 baseline＋10 mutant＋4 restored），每次只命中一个完整测试名。所有运行均正常 command_complete、signals_sent=0；最后恢复于 `2026-11-06T09:58:11.688Z` 完成，已明确释放 Rust 窗口。

产品候选固定为 `85defb3ad6492353170bc7bbddfbba4379a80fb9`。ranges 比较完整绑定 `4cd01d61c3a08265c4baa4b0586e9baca78e25f3`；refused／accepted／busy 比较完整绑定 `ea4327c8947257fa1a65a7563f3c5740a38ca902`。每一对 baseline／mutant 及对应恢复的 HEAD、argv、inputs、scope 与环境相同。各点只修改隔离 worker 的一个 token，finally 原字节恢复并 touch；全部产品及 fixture SHA 匹配，没有产品、协议或迁移变更，没有关票。

| 位点 | 票 | 文件与行 | 变异 | 结果 |
| --- | --- | --- | --- | --- |
| m01-run_manager-151 | 56 | `run_manager.rs:151` | `== -> !=` | KILLED |
| m02-files-54 | 61 | `run_manager/files.rs:54` | `false -> true` | KILLED |
| m03-files-56 | 61 | `run_manager/files.rs:56` | `\|\| -> &&` | KILLED |
| m04-files-56 | 61 | `run_manager/files.rs:56` | `!= -> ==` | KILLED |
| m05-files-56 | 61 | `run_manager/files.rs:56` | `+ -> -` | KILLED |
| m06-files-56 | 61 | `run_manager/files.rs:56` | `1 -> 0` | KILLED |
| m07-files-57 | 61 | `run_manager/files.rs:57` | `false -> true` | KILLED |
| m08-files-62 | 61 | `run_manager/files.rs:62` | `true -> false` | KILLED |
| m09-files-63 | 61 | `run_manager/files.rs:63` | `true -> false` | KILLED |
| m10-files-102 | 61 | `run_manager/files.rs:102` | `== -> !=` | KILLED |

`memory10-results.json` 绑定各点 baseline／mutant／compare 路径、receipt／report SHA、指定断言及完整测试名；原始证据位于 `runs/`。执行回执分别在 `execution-ranges-1/`、`execution-refused-1/`、`execution-remaining6-1/`。m07 的 accepted scope 选择在运行前保存，原 11 点准备材料、m07 旧 refused 计划、首次静态准备失败与所有旧 raw 保持原件。

## 保留的限制

m11 仍为 LEGACY_INVALID，本次新增运行 0。32 KiB 上限落在「说」的 UTF-8 字符中间，`end -= 0` 使非字符边界索引恒定，循环不会推进；旧 900 s timeout 保留，不追认 KILLED，不为消除此 mutant 改产品算法。原 Blob 的普通未变异检查不充当不同 argv 的 compare baseline。

四个旧 compile INVALID 同样保留，未为重复得到 INVALID 新增编译。按原 62 点冻结清单，余 52 条仍保留原分类：46 条 Fx 集成范围、1 条 supervisor probe、4 条 compile INVALID 和 1 条 Blob timeout INVALID；不表示这些条目都应再跑。普通 Turn pilot 仅有静态准备，未运行；59／64 已修复专门批次没有重复。

## 源码适用性

本次 Rust 证据只绑定固定 85de 产品／fixture／依赖快照。实际只读核对的集成 tip 为 85de 且工作区干净；另外核对 `640bfe4a140bc44b5f4fb29c9d91b4537aee1726` source59，十个位点所属的 `seq_range`、`ToolLife::take_step`、`Busy::drop` 三个函数与十个 token 均原字节一致，详见 `execution-remaining6-1/source-applicability.json`。没有在 source59 上另跑 Rust，也不以这些纯函数结论代替新 source 的完整 hook、普通 Turn、进程生命周期或 P1 验收。

比较与恢复全部结束后才归档提交；原始 receipt 的 git 身份不改写。未推送、未合主线、未写 GitHub。
