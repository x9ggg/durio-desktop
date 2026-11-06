# 72／72-A 最终独立整合核对

最终来源 `9a569dbeca10dec31ea7865307722a48147fd8fc`，产品 `93e596a949f8928774d907c101f8b15f53918a01`，集成起点 `a54f5b3a4ae518d273c2644070e9279c3777631e`。独占写权交接后，从来源建立 `codex/p1-merge-72-user-release`，正常 `git merge --no-commit refs/heads/codex/p1-remaining` 返回 `Already up to date`。没有产品、测试、配置或协议改动，原 source ref 保留。

本轮未发现下列限定范围内的剩余必需产品缺口。66／71 已 closed，72 保持 open，关闭与 73 开工由协调者结算。正常文档提交 hook 另存 `hook-result.json`／`hook-output.txt`；FF 后 HEAD／clean／保护清单回读见 `/private/tmp/durio-p1-72-final-merge-20261106/final-readback.json`。

## 原 72 六条 AC

| AC | 结论、依据与边界 |
| --- | --- |
| 1. Gateway 崩溃／断开阻新、收束、退避；恢复连接不等于恢复原执行 | 通过。当前 full 实际执行 Gateway SIGKILL 后新实例、1／2／4／8 退避与上限、退避中关机、余帧、原 Run 继续失败。中间非回收观察适配的两个真实有限后代 RED→GREEN／caller KILLED 在 `../../../checks/gateway-adaptation-20261106-1/`；当前通过名称见 `current-72-test-names.json`。 |
| 2. 先恢复持久记录，再核对 Accepted／进程／文件／授权／审批／未知事实 | 通过 P1 进程执行范围。当前 full 覆盖未交出／已交出未知、旧库、Pending 连续重开、真实 exit 5／输出、实际 lease、历史 result 未决门禁与 Collected 放行；恢复登记失败在 Relay 开放前沿 Result 拒绝启动。五份 A 原生 DB 另证原未知事实保留。 |
| 3. 停止／撤销／停用优先、旧审批失效、旧快照不复活撤权 | 通过当期入口。当前 full 的已记停止优先、重开审批 stale、撤销后最终派发／模型发送拒绝均 PASS。历史 `../../../native-1/` 在旧有效规则合成快照仍在时，实际证明新删除经强杀重开保留、下一命令仍待审批／未派发、旧审批失效。P1 无整库快照恢复入口；不外推为真实备份恢复或回滚旧库验收。 |
| 4. 仅可核实同一活执行才重连，重建须用户明确继续并用新 Run | 通过 P1 不重连路径。当前 full 覆盖宿主消失时 Gateway 退出、原 Run 失败、新实例只接新 Run；历史原生显式发送后新旧 Run 不同、Task 相同、无自动重放。recoveryView／gatewayView／Pi loop／control／审批持久化与历史来源逐 blob 相同，见 `historical-native-applicability.json`。 |
| 5. Run／Job 分别核对身份、占用、监督；PID 复用／孤儿／不明身份不误接管或误杀 | 通过。当前 full 的 PID 复用不发信号、实际孤儿、Run 实例／Job 来源 Run／用户终端、真实结局与 Pending 独立保留、连续重开实际 hold、Collected 正常释放均 PASS。A 只为具体缺身份遗留对象解除 hold，不改 OS collection／真实结局。 |
| 6. 自动＋实际强杀重启：保留记录、未知展示、旧批准失效、明确恢复 | 通过限定层次。当前 full 实际执行 Gateway SIGKILL 与 Host 子进程强杀重开。历史 native-1 的 identity-3..6／kill-3..5／exit-3..6 与 AX／PNG 证明三次 Tauri debug app 单 PID SIGKILL(-9)／同区重开、审批 stale、显式新 Run；来源 f8ecb20c 加路径守卫，不冒称当前构建同一次强杀。A 原生另有三次正常退出重开。后续恢复／Gateway 变化由当前 full 和中间真实入口回归覆盖，不机械重复 GUI；不是 Tier A、OS 崩溃或断电证据。 |

## 新增 72-A 与检查复用

[A 逐项验收](../../ACCEPTANCE.md)、[质量范围](../../QUALITY.md)与[原生范围](../../NATIVE-RESULT.md)成立：具体对象／当前 binding、显式动作和说明、真实 lease readiness、held→store 锁序、双击／过时／两个 writer、UPDATE／结果／真正 COMMIT 失败保占用、持久提交后逐对象释放、已有 result 不二次 capture／INSERT、启动登记失败不开放 Host 均有当前真实入口结果。

信号单名 exact ignored PASS；阳性后清 log，确认 marker 到真实 lease 可用窗口零 kill／killpg，不外推 shutdown。五个 Rust 行为点有效 KILLED、恢复 5 PASS；UI 六点当前有效 KILLED、十七点未变函数 hash 复用，不声称 57 个 scan 候选全部执行。

本轮实看 01／05／08 PNG，以 `mode=ro&immutable=1` 回读五份合成 DB：同一确认 ID／时刻／说明跨重开相同，原 ToolCall 整行和 unknown／Pending 保持，result 恰 1；Run／model_request 各 1，审批／接受／恢复未新增。55 工件物理 SHA 全符。仅新短 ID／合成账户元数据／NoCredentials／environmentNone 与每次四条 synthetic 自检，不证明真实 HOME 隔离或真实对象接受。Trace 新 label 单列有效 RED→GREEN，未声称在旧包观察新文字。

306 份 `.scratch/` 外产品条目与 93e 逐项一致，normal-hook-2 原 log SHA／暂存 tree／提交 tree 吻合：Node336／48／106 PASS，23 Rust 顶层 harness 合计 922 PASS／0 FAIL／25 ignored。M1–35 raw 与 a54f 逐条相等，75 稳定价格 M35 保持；M36 等原 SQL，decoded SHA `8961d73852996b3c68c2778bf081c8fb7ead6762849cf03ceb38719d50154e30`，control 仍 11。归档不改变这些输入，复用 full／native，仅正常 docs hook。

旧 Gateway 日志等待常量仍 1 SURVIVED；26 分钟人工强停无效、首次 compare INVALID、TDD／选择范围／旧 native guard harness 覆盖等限制保持，不改成全 K。旧 161 编译输入后来有一份 cfg(test) 锁词法块变化，新 full 实测覆盖；旧 334 c8／旧包文字不冒称新输入全同。

742 份旧 tracked 72 交付对象未改删。交接时保存源树 23,082 物理文件／946 links、旧 int 742 文件保护清单，见 `source-preservation.json.gz` 与摘要；源树不写文件／索引／ref，既有 raw、profile、备份、仍在的 harness／overlay 不清理。最终再次核对清单后归还写权。

## 单列的证据完整性限制

161 份 receipt 的 483 份 plan／stdout／stderr 中，481 份 SHA 吻合；唯一失配为历史无效 `frontend-coverage-1` 的 stdout／stderr。receipt 本来就是 RUNNER_ERROR／SIGTERM，不支撑任何必需 PASS／RED／K 或当前覆盖率。宣称 SHA、当前 SHA、与 93e／9a blob 和 source 物理文件相等的事实见 `migration-and-evidence.json`。失配原因未定；不重写 receipt／raw，不声称所有历史 receipt 原件完整吻合。

历史默认开发数据区误迁移事故和未知影响仍见 `../../../native-1/incident.md`；本轮未读取、枚举、修复。没有真实模型／凭证／Keychain、签名／TCC、push、main 或 GitHub 操作。技术交付与 P1 阶段、Tier A、真实用户接受分别判断。
