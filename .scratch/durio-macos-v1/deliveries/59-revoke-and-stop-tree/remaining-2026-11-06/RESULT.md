# 票 59：剩余归属覆盖与阴性自检修复

分支 `codex/p1-fix-59-remaining`，工作树 `/Users/nineofour/.codex/worktrees/durio-p1-fix-59-remaining/Durio-desktop`，基线 `ba1c29bf12844447f220ae22a6a67538f1574988`（含最新 72）。代码提交 `cd2aa4493e594f78d90a2025cb2042a8fcd111cb`。票 59 保持 open，等待独立 merger／协调者核对；本次不写 integration。

## 修复

59 将命令退出改为 `Option<ExecExit>` 后，阴性隔离自检仍用 `None != Some(Code0)` 判定，缺失实际退出也被认为通过。既有 `each_probe_needs_every_part_of_its_expected_outcome` 新增 None 断言，在旧产品函数得到 [有效首 RED](checks/red-unknown-exit/receipt.json)。现在 `refused` 必须匹配 `Some(exit)`，没有实际退出即失败；Code0 仍拒绝，非零 Code 与明确 Signal 保持原先的非成功语义，canary 约束不变，没有编造或改写退出／过程事实。[GREEN](checks/green-unknown-exit/receipt.json) 与 [回退 guard 的有效 K](checks/manual-missing-exit-guard.report.json) 均归档。该 guard 也用于票 55 的启动自检，协调者整合时需同步这一影响。

唯一生产改动为上述 `refused` 匹配。其余为有独立失效方式的覆盖：有限监督器协议夹具经真实 `stop_run`、撤销与 Run 生命周期入口验证即时停止、只影响目标 Run、宽限内迟到结果不丢失、迟迟不回答时安全网会关闭、未决占用保持和收束时通知正确 Run；取消握手用自行创建且三秒到期的自有监督器。协议夹具不执行模型命令、不 fork、不忽略 OS TERM，受控回报的 exit 5 是协议证据；实际 OS 退出、后代收束仍复用既有有限进程证据。本轮 Pending 真实组只含自有五秒自然退出的 sleep，只读取状态、不发清理信号。

## 剩余点与复用

[完整逐点表](remaining-points.md)、[精确 JSON](checks/classified-points.json) 对照 `attrib-65f557c6.json` 与完整 audit：59 的 run_manager 19 点、host supervisor 6 点共 25 点，最终 **22 K／2 编译 INVALID／1 等价 S**。两个 INVALID 是审批返回元组字段互换，类型不兼容。唯一 S 是撤销规则时构造的占位版本；当前仅交给按规则身份匹配、显式忽略版本的 `source_key`，0/1 不影响权限、持久记录或通知。

58 的两个遗漏 RM 点（旧 2426 `not_running(&key.0)`、2463 `pause_holds(&key.0)` 的 `0→1`）均有效 K，另列在逐点表；不改 58 tracker 或产品行为。其他票归属点未做。

此前把两个 `release` 安全网时间加法的存活称为等价，现已有相反证据：一处让后台安全网因 Duration 下溢退出，主测试明确观察监督器未按上限关闭；另一处提前关通道而丢失有效宽限内监督器回报的退出。第一处原 compare 匹配首个 panic 得 K；额外指定同失败段后续主断言的比较因工具只解析首个 panic 得 INVALID。原输出中的两处 panic、两份报告都保留，人工核对了主断言，不将额外 INVALID 计作 K。

历史四个存活及 relay timeout 已有 `repair-2026-11-06` 的有效后续 K，复用不重跑；Gateway 两个布尔 pattern 保持编译 INVALID，后续强杀事实交换 K 另有证据。[历史复用审计](checks/reused-historical.json) 与 [修复最终代码绑定](checks/repair-final-binding.json) 表明当前 platform 三份源码与 `8187b0ac` 最终代码逐字节一致。旧 10＋9 手工 K 与真实有限子进程证据保留，不拿旧工具 K 标签替代行为判断。

## 检查与绑定

- [最终恢复 7 测](checks/restored-final/receipt.json) PASS，声明输入与当前源码逐字节一致；[适用性](checks/final-applicability.json) 说明 r2 后仅提取同义 sleep 配置 helper 并新增只读通知用例，生产逻辑和已有测试含义未变。
- `check:evidence` 每次保存计划、原输出、输入 hash、源码 patch 与恢复 hash；每个 Rust mutant 预算与其通过基线一致为 900 秒，`CARGO_TARGET_DIR` 固定为本树的绝对 `target` 路径，串行复用已热依赖。mutator 用于精确扫描，所有本轮执行都是逐点手施＋canonical compare；没有运行旧 cap/cap2 或 mutator 的不安全超时清理。不是工具自动“100%”报告。
- [覆盖率 PASS](checks/coverage-harness-2/receipt.json)：透明 `RUSTC_WORKSPACE_WRAPPER` 只对真实 `durio_desktop --test` 加 `-C instrument-coverage`，依赖不插桩；固定工具版本、wrapper、可执行文件 hash、独立 `LLVM_PROFILE_FILE` 及实际目标见 [metadata](checks/coverage-raw-2/metadata.json)。当前 `refused` 的 None／Code0／非零 Code／Signal 来自同一真实函数，LCOV 100%，[crapper](checks/crapper-final.txt) CC 4／CRAP 4.0。其他未触及函数不冒充达标。
- [dryer 0.8](checks/dryer-final.txt) 无候选；[mutator RM 扫描](checks/mutator-rm-scan.txt)、[supervisor 最终扫描](checks/mutator-supervisor-final-scan.txt) 与逐点执行对应。
- 正常 pre-commit 的 [pnpm check](checks/code-hook.txt)：PASS（desktop 757／0／18 ignored，platform lib 32／0，supervisor native 28／0；其余 workspace 零失败）。[提交输入](checks/code-commit-input.json) 与 [结果](checks/code-commit-result.json) 绑定实际提交树及三个产品／测试文件 hash。没有因收尾再跑已适用的历史全量检查。

## 首失败与限制

首轮三个实际运行的 compare 因 baseline/mutant 的 timeoutMs 元数据不一致为 INVALID；其中 `begin_stop key.0→key.1` 原始存活揭示夹具会把 Provider 超时后 release 补发的 Stop 当成即时停止。后补冻结 Tokio 时钟的真实 Stop 帧门控，未推进 Provider 宽限前必须收到，r2 有效 K。另一个通知存活被批次自身通知掩盖，后用无 Change Batch 的只读入口独立补杀。两轮坐标／重复行校验均安全停止并恢复 hash；一元否定脚本最初误删 `!=` 内的 bang 造成编译无效，r4 精确删除 `!output` 后 K。所有首存活、错误 patch、原始 stdout/stderr 和 INVALID 都保留。

首次指标命令 `cargo rustc --bin ... --tests -- -C instrument-coverage` 因多 target 被 Cargo 拒绝，保存于 `coverage-harness`／`coverage-raw`；不是 RED 或测试通过。改为选择性 wrapper 后才取得有效覆盖。[行动日志](LOG.md) 和 [运行索引](checks/run-index.json) 给出全部回执。

新增迁移 0 条，协议／共享接口 0 处；可能合入冲突文件仅 `supervisor.rs`、`run_manager/tests/stop.rs` 及新增 `stop/bounded.rs`。不访问默认宿主数据区、真实模型、Keychain、签名或 TCC；未启动原生 GUI，未推送、未合主线、未写 GitHub，未添加虚假 coauthor。未新增待授权动作。既有进程组外 `setsid` 等范围限制不扩大；本轮不宣称 59 整票或整个 P1 已接受。

收尾孤儿检查：[本树 cwd／命令路径 PPID=1 清单](checks/orphans-after-hook.json)为空；未发送额外清理信号。
