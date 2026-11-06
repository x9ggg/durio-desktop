# 71 usageRows 质量门槛修复（2026-11-06）

基线：`ed7f19e0789afbabb4770754b488230e1cd8f9ec`；分支：`codex/p1-fix-71-usage-metrics`。工作只针对 `usageRows` 最终 CRAP 10.0 超出每函数 < 10 的既定门槛。旧关闭记录、9.0 测量与全部原始证据保留；票仍为 `State: open`，等待独立 merger 核对。

本次为行为保持重构，没有可声称的新 RED。先通过产品既有 `usageRows` 入口的测试固定当前行为，再调整结构，以同一测试参数验证。覆盖范围包括未返回字段与真实 0、部分累计快照、逐字段终值优先、迟到报告单列，以及未记录 Attempt 的未知含义。

## 行动记录

1. 核对工作树干净、分支与基线；读取项目约定、票 71、票 47 Testing Decisions、领域依据、共同简报与 `ub-mode`，确认授权限于本地实现、检查和提交。
2. 对照定向核对记录及票 75 的最终测量：`usageRows` 为 CC 10、覆盖 100%、CRAP 10.0，现有实现混合了状态、逐字段取值和来源文案三项展示职责。
3. 建立 `plans/usage-green.json`：运行整个既有 `runView.test.ts`，精确要求五条 usage 行为用例通过；证据输入包含前端源码、协议、依赖锁与检查入口。

4. 修改前的整份 `runView.test.ts` 通过（`checks/before-refactor/`）；提取只处理来源文案的私有 `usageSource`，并用同一计划确认修改后通过（`checks/after-refactor/`）。逐字段取值、`unrecorded` 优先分支、迟到报告的处理原样保留。
5. 按约定在 `apps/desktop` 下执行完整 c8：324 项通过、0 失败／skip（`checks/frontend-coverage/`）；LCOV 原字节归档为 `checks/coverage-lcov.info`。
6. `crapper --use-existing-coverage` 同时量 `runView.ts` 与消费它的 `RunsPanel.tsx`：`usageRows` CC 8／覆盖 100%／CRAP 8.0，`usageSource` CC 3／覆盖 100%／CRAP 3.0；整个选定范围均 < 10（`checks/crapper/`）。组件 0% 覆盖如实保留，未把本轮纯视图检查说成原生验收。
7. `dryer --threshold 0.8` 在相同 TS／TSX 范围没有重复候选（`checks/dryer/`）。自动 `mutator` 只选 `usageRows`／来源文案及相邻迟到行：10 点 KILLED（usageRows 9、lateLine 1），0 存活／未覆盖（`checks/mutator/`）；`usageSource` 工具识别为 0 点。
8. 为 `usageSource` 的两项独立决策做精确手工变异，均沿用既有产品入口和修改后的通过基线：
   - 把 snapshot 来源提前到 final 之前，只有“终值逐字段优先”用例失败；同一失败诊断明确显示 final 来源被 snapshot 来源覆盖（`checks/manual-source-priority/`；比较为 KILLED，`checks/manual-source-priority-report.json`）。
   - 把已知 snapshot 来源说成“服务商未返回”，只有“中断调用的已知部分值与未知终值”用例失败（`checks/manual-snapshot-source/`；比较为 KILLED，`checks/manual-snapshot-source-report.json`）。
   - 两次都从本工作树唯一 `target/71-quality-mutants/runView.final.ts` 还原并 touch，SHA-256 均与 `checks/final-source-sha256.txt` 相同；恢复后的整份入口测试通过（`checks/after-mutations/`）。这些失败是验证行为保护的 mutant，不能追认为新功能 RED。
9. 首次正常提交 hook 在未改动的 Rust 用例 `a_background_writer_that_ignores_the_stop_is_killed_after_the_grace_and_writes_no_more` 上失败，`Some(Collected { forced: false })` 与期望 `forced: true` 不符；758 通过、1 失败、18 ignored。代码提交未产生，暂存树仍为 `7d8be9d707f0ad0e0395c3e18d22f550115f144b`（`checks/pre-commit-code/`）。此前协议、格式、文档、类型、clippy、前端 324、Gateway 48 与脚本夹具 106 项均通过。
10. 首次 hook 后按 PPID=1、cwd 属于本工作树及其 mutation-workers 的范围审计，匹配自有孤儿为 0（`checks/orphans-before-retry.json`），未发送信号。只读核对显示 `shell-writer` 在后台子 shell 之外发布 PID，测试见 PID 后就停止；这并不证明子 shell 已装 `trap '' TERM`，与本次表现相容，但本轮未验证根因，也不改生命周期实现或夹具。
11. 保持所有源码与测试不变，集中复跑该失败用例：1/1 通过（`checks/hook-failure-focused/`）。在完全相同暂存树上重试正常 hook，保留两轮原始输出；单次集中通过不能证明该波动已修复。
12. 第二次正常 hook 的原 stop 用例通过，另一个未改动用例 `terminal::tests::when_control_of_a_ready_server_is_lost_its_state_is_unconfirmed` 在 `Fx::start` 失败：宿主拒绝启动，因为临时端口 `64533` 已被占用。本轮仍为 758 通过、1 失败、18 ignored，未产生提交（`checks/pre-commit-code-retry-1/`）。该用例集中复跑为 1/1 通过（`checks/hook-port-failure-focused/`）；未声称端口竞争已修复。
13. 只读核对端口入口：`test_support::free_port` bind `127.0.0.1:0` 后只返回端口号，listener 随返回被释放；终端测试之后才调用 `start(service(...port...))`，存在先探测再释放的 TOCTOU 窗口。失败时冲突进程的身份没有被记录，本轮不推定归属。没有改端口或 Rust 夹具。
14. 协调者要求其余完整 hook 串行执行，并允许下一轮完整正常 hook 显式 `RUST_TEST_THREADS=1`；保留全部测试及测试内部并发。本轮先等待放行，避免与票 59 merger 的完整检查重叠。
15. 收到协调者明确放行后，在同一暂存树 `7d8be9d707f0ad0e0395c3e18d22f550115f144b` 启动第三轮完整正常 hook，显式环境仅增加 `RUST_TEST_THREADS=1`；源码、测试与检查命令不变（`checks/pre-commit-code-serial/input.json`、`output.txt`）。第三轮提交说明使用中文，前两轮未产生提交的英文说明原件也保留。
16. 第三轮主体结束后立即向协调者释放检查窗口：FAIL，仍为 758 通过、1 失败、18 ignored（Rust 主体 374.53s）。前两项 stop／terminal 用例均通过；本轮唯一失败为未改动的 `editor::tests::a_write_cut_short_is_reported_with_what_the_disk_holds_afterwards`，`editor/tests.rs:1288` 的“the child reports the outcome”未找到标记。代码提交仍未产生；原始输出与结果存于 `checks/pre-commit-code-serial/`，不自行再起全量。
17. 只读核对第三项：父例先确认子进程成功退出，再用逐行 `strip_prefix("OUTCOME ")` 取结果；子例以 `--ignored --nocapture` 运行并继承 `RUST_TEST_THREADS=1`。怀疑单线程 libtest 的输出前缀影响结果所在行，尚未用原始子输出确认；没有证据表明写入行为失败，也不将它记为已修复。
18. 经协调者明确批准，用第三轮实际测试二进制、同一原 child 参数顺序对照 `RUST_TEST_THREADS=1` 与 `4`，其余环境不变；执行脚本为 `scripts/probe-child-output.py`。两次 child 都 exit 0，实际 1 passed／0 failed／0 ignored，且都只出现一个 OUTCOME。`threads=1` 的标记同行前缀确为 `test editor::tests::save_cut_short_child_process ... `；`threads=4` 的标记位于行首。二进制前后 SHA 相同（`checks/editor-child-output-probe/`）。
19. 两份 child stdout 均为 23,593,352 bytes，始终经 pipe 捕获，child 退出后由父进程 gzip 保存，未将 child stdout 重定向至 regular file；gzip 大小为 69,053／69,045 bytes。原始字节 SHA、压缩字节 SHA、status、真实命中数、有限行前缀均有记录，并已解压核对长度与 SHA，没有将几十 MB JSON 打印到聊天。
20. 同一实际测试二进制的既有父用例顺序对照也确认：`RUST_TEST_THREADS=1` 为 TEST_FAILED，命中“the child reports the outcome”；`=4` 为 PASS，精确命中 1 项（`checks/editor-parent-threads-1/`、`editor-parent-threads-4/`）。这把第三项定位为测试解析与新串行环境的交互，而不是写入行为失败；没有修改产品或测试，也没有声称前两项失败已修复。
21. 给协调者的最小建议：让 `save_cut_short_child_process` 的 OUTCOME 输出显式先换行，以形成父解析要求的行边界；保留父 `strip_prefix` 与 RLIMIT 行为，交 fresh 实现者在 1／4 两个环境验证。没有在本票扩大实现，继续等待后续完整 hook 的安排。
22. 收到协调者第四轮明确放行后，再次核对产品暂存仍只有 `runView.ts`，同一暂存树、源码 Blob 与 SHA 均未变。显式恢复 `RUST_TEST_THREADS=4`，不同 worktree 的完整 hook 仍由协调者串行安排；没有重跑已通过的 TS 覆盖／指标／变异专项。
23. 第四轮完整正常 hook 的 `pnpm check` PASS，随后正常生成代码提交 `d82f351a025c5dcdf669475b533b984f83dba382`。主体结束即向协调者释放全量窗口。主宿主测试为 759 通过／0 失败／18 ignored，其余工作区、平台、协议与监督器测试也通过；完整原始输出和逐项 Rust 结果保存在 `checks/pre-commit-code-threads-4/`。
24. 完整 hook 后按 PPID=1、cwd 属于本工作树／mutation-workers 的范围审计，自有孤儿为 0（`checks/orphans-after-fullhook.json`），未发送信号；Git commit 命令最终 exit 0。接下来仅归档本票文档和原证据，产品文件保持与代码提交相同。

## 语义核对

| 条件 | 保持的可观察行为 | 依据 |
| --- | --- | --- |
| 没有 usage／字段为 null 或缺失 | 普通 Attempt 显示“服务商未返回 usage”／“未返回”；不会补 0 | 既有缺失值用例；逐字段代码未改 |
| 服务商返回真实 0 | 显示 `0`，不落入缺失分支 | 缺失值和终值优先用例；自动变异覆盖判空条件 |
| 只有累计 snapshot | 已知字段带“部分”，来源说明最终用量未知 | 中断用例；手工 snapshot 来源 mutant |
| final 与 snapshot 同时存在 | 来源为 final；final 已返回字段优先，没返回字段保留 snapshot 部分值 | 终值优先用例；手工来源优先级 mutant |
| 首个终止事件与其后的报告 | 首终值保持可信；迟到报告与终值分开，不覆盖或重复累加 | 正常 hook 中的既有 relay、store 与真实 Pi／假上游 history 用例 |
| 有迟到报告 | 单列、保留原值与来源，不改写各字段 | 迟到用例；lateLine 自动 mutant |
| `unrecorded` Attempt | 来源和各字段为未知，迟到行为空；与普通未返回有别 | 原生问题的既有入口用例；状态分支未改，自动 mutant |

本次没有迁移、协议、价格或宿主行为改动；没有运行真实模型、Keychain、签名、TCC、默认宿主数据或 GUI。原有原生验收继续仅适用于原记录对象；本次没有新增相关行为。

## 首次失败与剩余工作

本轮质量专项检查首次即通过；最早的失败是刻意颠倒来源优先级的手工变异，原始 stdout／stderr、输入哈希与比较结果均保存，未声称是产品缺陷或 TDD RED。首个非刻意检查失败为上列正常 hook 的停止用例；第二轮为端口冲突，第三轮为编辑器子输出标记。原始失败与无源码改动的集中通过都保留，不据后者删除前者。第三项的环境交互已通过原始 child 与父用例对照定位，本工作树未修复；前两项首因没有由本票确认。第四轮完整检查通过不表示前三项已经修复，单独修复与整合由协调者安排。票维持 open，整合与关闭交独立 merger。

## 提交与检查输入绑定

- 代码提交：`d82f351a025c5dcdf669475b533b984f83dba382`，只含 `runView.ts` 的 11 增／4 删，没有署名 trailer。
- 四轮暂存树与成功代码提交树均为 `7d8be9d707f0ad0e0395c3e18d22f550115f144b`；产品源 Blob 为 `3108d9e28c248a28b056c859ebd93befc8df37a2`，SHA-256 为 `35a10d794978fdf891bab146f4ab7b0511283da930869cac561b541be1a1c683`。
- `checks/pre-commit-code-threads-4/input.json` 保存明确环境、原 HEAD、暂存树与工作区／索引源一致性；`result.json` 保存 hook／commit exit 0、完整 commit SHA、提交树、原始输出 SHA，并逐项核对先前通过的 TS／指标／变异证据源 SHA 未变，因此结果仍适用。
- 文档和全部产品检查／诊断原始证据作为后续 docs 提交归档，不增加产品改动；最终 HEAD 由 Git 与交接消息标识。最后文档提交自身的暂存输入与正常 hook 原始输出保存在 `checks/final-docs-commit.{input.json,output.txt}`，仅这两个本地文件由本目录 `.gitignore` 排除，避免记录自身提交的循环；它们不作为另一次产品检查。

工具链见 `checks/toolchain.json` 与 `checks/c8-resolution.json`：固定 sidecar Node `v26.13.0`、pnpm `12.16.1`、实际 c8 缓存包 `12.0.0`。c8 的 `--version` 输出为 `unknown`，原样保留；版本依据为实际入口所处包的 `package.json` 与其 SHA-256，不将该 CLI 字串当成已识别版本。
