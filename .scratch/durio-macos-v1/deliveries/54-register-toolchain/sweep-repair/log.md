# 54 冻结变异修复记录

- 2026-11-06：由 a9cc4c5a 建独立树；核对 47/54、testing.md、ub-mode、tdd、共用简报与 handoff。
- 冻结 resume-4 的 167/419 为有效存活；resume-5 的 623 是原生 SIGSEGV INVALID，缓冲初值和存储错误列号保留等价判断。
- 167：先补公开 discover/register 的应用数据与凭证目录祖先、后代拒绝检查，正常 Homebrew 登记作为阳性对照；仅合成临时目录。将夹具数据区移到一层合成安装根内，避免 HOME 上级门控掩盖应用数据祖先条件。
- 167：正常代码基线 PASS；仅将控制包含 OR 改 AND 后，新用例因控制区资源成为候选而 TEST_FAILED；check:evidence compare 为 KILLED。源码已逐字恢复并 touch。
- 419：先新增取消 discover future 的受控测试；假登录 shell 写 PID 后 exec 单个 sleep，取消已开始的发现；捕获进程身份并在失败时仅逐 PID TERM 清理。该用例不声称取消能收束任意后代组。
- 419：原代码基线 PASS；kill_on_drop(false) 的用例因存活 shell 断言 TEST_FAILED，canonical 比较 KILLED；已恢复源码并 touch。
- 通过正常/变异用例后，将测试等待 helper 收为 tokio timeout 的观察循环（减少分支，不改变被测行为）。最终 mutator 仅选 167/419，单 worker、60×、本树绝对热 target；26 项合成 Toolchain 基线 PASS，两处均由预期测试断言失败；无超时/TERM/BLOCKED，危险 fork 夹具明确 skip。
- 品质先跑 dryer（≥0.8 无重复）与 CC；继续用仅插桩 desktop 测试 crate 的 LLVM 覆盖测受影响测试与所属生产文件，避免为测试变更新建全量插桩依赖缓存。
- 最终 LLVM 只插桩 desktop 测试 crate，26 项合成用例 PASS。新增/修改函数 CRAP：fx=1、控制边界用例=3、取消用例=5、观察 helper=2；所属生产文件所有函数 ≤9。dryer ≥0.8 无重复。既有危险 fork 用例未跑，覆盖报告的 42 仅是该未改测试被排除的结果。
- mutator/覆盖结束后按 cwd 筛查本树与 worker 的 PPID 1 进程，无遗留，不发清理信号。生产 toolchain.rs 已与 HEAD 一致，未修改平台、协议或迁移。
- 开始暂存本轮测试与证据，由现有 pre-commit 执行完整 pnpm check；raw 输出另存 checks/pre-commit-code.txt。
- 代码提交 e9ddcdf9abde75a5f18f8c74f3fc5140707e2edc 的现有 pre-commit 完整 pnpm check PASS；已保存 raw。hook 后曾观察到既有 platform session.rs 夹具 sleep 60（PID 67109）；核对时自然退出，最终本树 PPID 1/cwd 快照为空，未发清理信号。
- 写本票 open 修复记录与 report.md，列明两点新 K、两个等价和 SIGSEGV INVALID；没有改主题 README/SYNC、平台或产品实现。准备文档检查与记录提交。
