# Gateway 退出窗口修复：本地整合核对

2026-11-06。票树起点 `5820ec23b95ca08efcc9496081a2cf2c3a769a09`；集成起点 `a0ea3d30c430287e63bae8cff1b2984626095a02`。两棵工作树起初均干净。票 59 保持 open；本记录不构成整票或 P1 接受。

票树以 `git merge --no-ff --no-commit codex/p1-remaining` 吸收集成分支，随后正常提交为 `76e4ca62ec38218f67b7a3cfd8ed1384dbfe8b4a`。共同基线 `2008826c8cc9a8f31c3c93ea4af99d26175279eb`；双方变更路径没有交集，集成侧没有新增产品文件变化，合并没有冲突、迁移或协议变更。[merge-input.json](merge-input.json) 与 [merge-result.json](merge-result.json) 保存双亲、暂存树与实际提交树的核对；未添加 Co-Authored-By。

## 来源与验证

- [source-audit.json](source-audit.json)：四份当前源码的 SHA-256 与原正常 hook 所检提交 `e1c985dee03639f87eac8db78f701918eaaa7574` 完全一致；所有非 `.scratch/` 路径也无差异。README 与 SYNC 等于集成起点，票 59 等于票树起点，未另行编辑其他票。票 62 保留的未提交测试与票 72 的合并工作均未借用或改动。
- [evidence-audit.json](evidence-audit.json)：只读核对 20 份回执及九份 KILLED 报告的原始产物、回执 SHA-256 和运行前后输入稳定性。三份正式 RED 均为目标测试实际失败，分别命中退出窗口误报、错误 child 仍发 TERM、监督器提前回收后的 NotFound。九份比较复用原结论，本轮没有重跑变异或生成新的 RED。
- 复用原最终联合回归 48 通过／3 ignored、队列入口 1 通过和有限自然退出样本 8/8；有限后代的真实入口证据仍按原范围解释。原正常完整 `pnpm check` 为 desktop 712 通过／16 ignored、平台 lib 32 通过、监督器 native 28 通过，其余 workspace 零失败。本轮输入没有变化，未重复这些测试。
- [pre-commit.txt](pre-commit.txt)：本次正常仓库 hook PASS。由于合并相对票树只新增记录，hook 按现有入口执行文档检查，选中 README、SYNC、票 53，归档明确 excluded；本轮没有声称重新运行完整 `pnpm check`。[diff-check-product.json](diff-check-product.json) 的产品差异检查 exit 0。
- [own-process-snapshot.json](own-process-snapshot.json)：hook 后，本用户 cwd 在本票树下的 PPID=1 清单为空；没有发送额外清理信号。此观察不证明其他路径或其他工作树没有进程。

## 保留限制与交接

原首个正常 hook 的服务启动失败仍原因未定；后续定向和完整范围通过不能追认其原因。历史 INCOMPLETE、编译无效变异、初始指标和失败记录原样保留。九份手工 KILLED 与工具报告中的 COMPILE_ERROR 分开，不把编译失败计作行为杀死。

产品收束保留 Child 与 waitid 所有权 guard、Gateway 及两个监督器 caller 的非回收观察；权限拒绝后最多独立等待两秒，再只读确认整组。真实组长退出不独自解除持续不可观测组的未决状态；实际强杀尝试事实与退出原因分别保留。进程组外 `setsid` 的既有限制仍在。

票 59 的其他归属位点仍交协调者继续核对。票 72 的握手前等待和通道关闭后 300 ms 等待仍需在后续合并接入非回收观察／收束后读状态；本轮没有提前整合票 72，也不宣告票 62 的未提交测试已通过。

未运行原生产品、默认应用数据区、真实模型、Keychain、签名或 TCC 验收；未推送、未合主线、未写远端、未删除工作树。完成证据记录提交后，仅将 `codex/p1-remaining` 快进到本票分支。
