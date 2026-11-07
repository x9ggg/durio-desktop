# 61 剩余十九点：产品 01b4ce0d 静态绑定

339 源文件、19 个 active 原位点、11 个精确 FQN 组、49 份同组参数一致的计划已静态准备。**没有编译、执行夹具或产生新的 K／S／compile INVALID；runtime gate 为 false。** `r29` caller 已删除并退休，不生成变异或比较；`not_started_for_gap` 仍是既有同一个 helper site，累计 3 个 caller scopes。

产品 pin `01b4ce0d593543a70d7c121e54b92dca05ebcc98`；本树正常 FF 的 INT checkpoint `50ce3a7a82bf9bc20ee78633ac4b47346abaf9c8`。与 pending-map 的七文件逐 SHA 一致。产品源自已由 root 验证的正常 full PASS（Node 367／48／125；Rust 931／0／25）；本包未重跑，也不把该结果改名为本包 baseline。

最小第一组为 `wire-first`，先只请求其 baseline：

```text
run_manager::tests::measurement_file_remaining::the_first_real_pi_file_step_is_consumed_as_new_work_before_stopping
```

该组包含 `rm52`、`rm54`，使用真实 Pi 首次 read 与实际 `receive_tool` 消费结果的只读观察。后续步骤由 [commands.json](commands.json) 给出，不自动排队。各组、最小入口和复用规则见 [group-plan.json](group-plan.json)。实际运行须 root 单独授予精确 FQN／variant 和唯一 Rust 窗口，完成 fresh source／runtime／tool／env 核对、无注入检查和每次新 build ≥4 GiB 资源检查；不能以静态检查代替。

夹具复用产品 `SupervisorHub::test_processes()`，没有重复进程注册；全局 `Fx Drop` 保留，本测量实例 `extra_cleanup=false`。FIFO／socket lane 的 panic-safe 自然释放、产品正常 stop／shutdown、正 PID＋start 只读资源审计先于业务断言。持久化 `Running` 继续作为业务事实；可写结果表的未派发 ToolCall 必须 `NotStarted`。不增加清理，不调用私有 `receive_tool`，不造 ToolCall／proposal／gate 状态。

控制器继承 55 v2 修正：实际脚本为普通文件且 `realpath==argv`；内层 `Popen` 900s、外层 evidence 2147483647ms；只有 timeout／interrupt 才可对已捕获的正 PID、完整且 fresh 的 parent/start 链、未变 allowed cwd 发单 PID TERM。普通退出后仍有进程只记 INVALID 并保留现场；没有 group/KILL／升级／超时计 K。

运行时复用本树原 `runtime-61-extension-7511556b-1`，仅新增新 worker 的 3 个解析链接，旧 runtime／worker 字节及链接不改。本包以 SHA 绑定旧 21,999 文件／597 链接 manifest，只核对 Node、Pi package 元数据、lock 和实际 protocol 解析的 2 个源文件；本阶段不重扫全闭包。全量 fresh 核对保留给实际窗口。历史安装 lock 与当前源码 lock 分别记录，不声称按当前 lock 新安装。Cargo／rustc 当前身份保留 null，历史身份仅为 pointer；实际窗口须填入并把激活 binding、实际 environment／tools 原件纳入 raw evidence inputs。

一个有效 PASS baseline 可供同组、同 FQN、完整适用条件一致的单点比较。每点立即恢复精确字节／mode／资源状态，可引用仍适用的确定性 PASS，不能伪造新 restored receipt；49 份计划中的 restored 项是变化、失败、未覆盖风险或明确复验要求出现时的备用入口。当前十九点都没有已接受的新 baseline。旧 751 F2 业务 RED 永远不作 PASS；永久 native gate regression 和共享 helper K 仅是独立契约证据。

原 [751 RED](../runtime-window-F2-20261107-2/README.md)、首空间 guard INVALID、017b／751 包及全部原件保持。原 62 台账仍由 [accounting](../post-fix61-static-map-20261107-1/accounting.pending.json) 记录：32 原位点 K、3 retired、21 Fx、probe 1、4 旧 compile INVALID、m11 历史 timeout 1。本包不更新未运行点结论；`rm56/rm57` 仍属待实际编译的 Fx。

源、夹具、位点与工具分别见 [source-manifest](source-manifest.json)、[fixture.diff](fixture.diff)、[source-map](source-map.json)、[tool-manifest](tool-manifest.json)；闭包来源及有限核对见 [runtime-manifest](runtime-manifest.json)。静态报告为 [static-verify](../static-verify-01b4ce0d-1.json)。[模板](../rebind-01b4ce0d-templates/) 可再生成新目录，旧目录不得覆盖。
