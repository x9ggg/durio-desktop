# 50／71 串行整合与 68／76 阻塞记录

本次交付只接入已通过普通完整 hook 的 **50／71**。产品候选为 `aa4fad01f47d9637fcc7341ca9e649e036e37de3`；纯文档归档提交后，由唯一 integration 树从 `53d57777a195e6f1924ca6bcd086ab0056dea18e` 快进。68 的失败接合已完整保存并正常 abort，76 等待 fresh 修复；两者均不声称已进入或通过。详细操作见 [LOG](serial-20261106/LOG.md)。

| 步骤 | 固定来源／结果 | 正常 hook |
| --- | --- | --- |
| integration → 50 合并树 | 50 来源 `2d074dfe5ea73c8c400b0c964f14770ff9e5f812`；merge `2a2a33cd796f7d91cff89de99b277db109187d7b` | PASS；Node 324／48／106，desktop 769 passed／18 ignored，其余 Rust workspace 全通过 |
| 71 → 合并树 | 来源 `48a5fe95af782d17acea7bf089b64dec3bcacbd5`；merge `aa4fad01f47d9637fcc7341ca9e649e036e37de3` | PASS；同上，256 个源码输入前后稳定，stage＝commit tree |
| 68 准备接合 | 来源 `102462425bb5a16972be3392e39bd3f862a2ea3f`；67 个暂存路径逐字节相同，无手工源码 | FAIL；Node 326／48／106、desktop 769／18 ignored 通过，最终 supervisor 29 passed／1 failed；未提交／未进入 |
| 76 独立核对 | 固定来源 `c71237c9d3361a22fd0b733a958ce880acd812bf` 导出原脚本 | 两个真实脚本入口合成场景 RED；未接合／未进入 |

50 的产品差异仅 `editor/tests.rs` 中 `OUTCOME` 前置换行。71 仅将 usage 来源文案提取为 `usageSource`；与来源逐字节相同。71 的冲突只在票据认领和追加记录：保留 integration 的精确 agent／branch，来源 Assignee 原文另留历史，双方认领评论、完整 Quality repair、首失败和 Sync／Updated／提交记录全部保留；State 仍 open，关闭交协调者。

当前 README／SYNC、59／63／64 关闭状态、72-A 用户决定及原事故记录沿用 integration；协议、迁移、存储和运行时 Rust 行为均没有新增改动。[交付源码绑定](serial-20261106/delivery-source-binding.json) 验证当前产品仅 editor 测试与 runView 两文件变化、10 个 integration 保护路径原样、全部来源 ref 保留。原 9 个 audit 文件未覆盖；39 receipts／111 原始产物仍使用其真实 verdict 和来源，50 的 `SOURCE_CHANGED` 流程偏差及全部首失败原样，未伪改为 PASS。专项指标／变异／1 与 4 线程等适用结果未机械重跑。

68 的首失败为 `a_background_writer_that_ignores_the_stop_is_killed_after_the_grace_while_the_leader_is_held`，`crates/supervisor/tests/supervisor.rs:434` 实际 `Pending`（进程组查询 EPERM），预期 `Collected { forced: true }`。三轮 hook 的 147 个 Rust／Cargo 输入相同，前两轮该例 PASS，第三轮 FAIL，不能据此前通过消除失败或认定归因。详见 [固定失败归属](serial-20261106/03-failure-origin.json)、[原始 stderr](serial-20261106/03-commit-68/pre-commit.stderr.txt)。未重跑 Rust、未改夹具；只读 exact argv／本树监督器路径扫描 0 候选，不声称全机无孤儿，未发信号。后续诊断交协调者。

68 的完整准备树 `2089bb6ed276644dfbeec50afbda7f7569332c6e` 固定在 `refs/codex/merge-quality/68-prepared-20261106`；[保全记录](serial-20261106/03-prepared-68-preservation.json)、[精确 diff](serial-20261106/03-prepared-68-exact.diff)、MERGE_*／ORIG_HEAD 原字节及[正常 abort 回读](serial-20261106/03-normal-abort.json) 均保留。abort 后 59 个已有未跟踪审计文件哈希全部相同，source68 ref 未动。

76 的新增 RED 经过真实脚本入口：哈希期间输出变成目录或目录 symlink，`mv -n` 把 staging 清单写入该目录且 exit 0；两条目标断言都失败。详见[探针说明与原始 receipt](serial-20261106/76-late-directory-probe/README.md)。只用自建临时目录；旧来源 12 项通过材料不改写，缺陷交 fresh implementer。原失败 octopus 的 stdout／stderr／report 也保持原样。

本次全部 git commit 走正常 hook，无 `--no-verify`、无伪造 CoAuthor、无 ours／commit-tree／stash／hard reset；没有推送、主线、GitHub、真实模型、Keychain、签名、TCC、GUI 或默认应用数据操作。最终纯 docs hook 与 FF 的原始捕获在仓库外独立目录，避免将归档提交再次包装进 check:evidence 或制造自包含提交循环；协调者交接包含完整路径与最终 SHA。

最终纯文档提交／快进原始捕获目录：`/private/tmp/durio-merge-quality-finalization-20261106-kt_jvx0g`。
