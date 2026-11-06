# 68 需求确认显示修复日志

- 2026-11-06：在指定干净基线 `2c413e4304068066192eb3e117cd327b1c0e883a` 上开始；只处理 `VerificationView` 已有需求判断在计划条目的显示。读取 68、47、相关领域决议、测试约定及 `implement-spec`／`ub-mode`／`tdd`；不改引擎、协议、迁移与其他票。
- 已核对协调者的真实纯视图 RED 与 75 的既有原生观察指针。当前 `itemRows` 的 requirement 分支固定使用未验证文案；`judgmentRow` 已有当前结论、依据与失效理由的投影。
- 先在既有视图测试加入需求确认前、确认后、相关变化后失效，以及缺报告／缺当前条目的回退。首个断言要求确认后的计划条目显示通过；尚未修改产品代码。
- `checks/red-current-requirement/` 命中唯一预期测试：`未验证 !== 通过`（断言失败，源码前后哈希相同）。RED 计划的环境说明误写旧版 Node 24.15.0；实际 argv 一直为本树随包 Node，随后 `--version` 核实为 v26.13.0（证据 runner 自身为 v26.8.2）。保留原计划与 receipt，后续计划已更正；该文案错误不影响真实失败的归属。
- 最小实现：`itemRows` 按条目 key 读取同一当前报告的判断，`requirementCell` 复用 `judgmentRow`；来源明确为用户确认。没有当前判断时沿用原待验收说明，命令条目仍走原 `CheckEvidence` 投影。
- `checks/green-current-requirement/`：17 项视图测试通过；桌面 typecheck 通过。`c8-full-frontend.txt`：全部 326 项前端测试通过，原始 LCOV 保存为 `full-frontend.lcov`。
- `crapper-ui.txt`：`itemRows` CRAP 7.0、`requirementCell` CRAP 3.0；纳入未改的 `VerificationPanel.tsx`，所有所测函数 <10。`dryer-ui-and-tests.txt`：阈值 0.8，无重复候选。
- 自动变异只运行两个改动函数的 8 个位点，全部 KILLED；全文件扫描 64 位点，不把未运行的位点计为全杀。手工精确核对固定未验证、错条目匹配、丢失失效理由、将确认冒充 ToolCall 四种独立错误，均由目标断言杀死，`compare-*.json` 全部 KILLED。逐项核对失败内容；每次还原原字节并更新时间，`green-after-mutations/` 17 项通过。
- 最终产品提交的完整 hook 按协调者要求串行排队，避免与其他 worktree 的生命周期测试争抢资源；不修改 Rust 或缩减检查范围。
- 协调者唤回并放行正常 hook，指定 `RUST_TEST_THREADS=4`（没有执行过 threads=1 的 hook）。启动前核对暂存树仍为 `457668485e15dd3708aadf7530a696b1342800a7`，GREEN 的 6 项输入哈希不变；正常 `git commit` 的完整 `pnpm check` 通过，生成产品提交 `925aff739e0be7c5c66a0dacab295350d106b8ed`。主体结束立即回报 PASS 并释放全量窗口。
- 原始 hook 输出 `checks/pre-commit-code.txt` 与 `code-hook-start.json`／`code-hook-binding.json` 保存实际命令、环境、日志哈希及 tree／commit 绑定。前端 326、Gateway 48、fixtures 106、desktop Rust 759 passed／18 ignored，其余 Rust 工作区套件通过；未跳过或缩小检查。
- 只读审计发现自身 `crates/platform` cwd 下 PPID=1 的 `sleep 60`（PID 74359），对应当前 hook 的 `session.rs:22` 夹具且启动时间在本轮；准备对正 PID 做受控回收前再次核对，进程已自然退出，未发信号。原始审计、重新核对与最终审计均保留。
- 产品提交后只追加本票记录与原始证据；不重复已通过的定向、覆盖率或变异检查，不触及集成分支。
