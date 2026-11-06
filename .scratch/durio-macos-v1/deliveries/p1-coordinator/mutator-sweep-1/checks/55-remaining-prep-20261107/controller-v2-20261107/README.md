# 55 controller v2：有限逐 PID 收束的静态修正

本版只修测量 controller／audit 与计划 metadata。**没有运行 Rust、fixture、进程跟踪或信号路径，也没有新增 baseline／K／S。** 两个业务场景和原 resource proof 完全不改；`probe` 仍未测，不实施其后续结构方案。

产品源固定 `7511556b0ad9dca8beea66c043e0fa7a6c8e6989`，本轮父树起点为 `49ef6d51b8747cd5f474fe06a66cb97a6af64c74`。继续使用同一个自有 `worker-7511556b-2`／`runtime-7511556b-2`，不克隆运行时或产品树。新候选位于 `../bound-7511556b-4/`；旧 bound1／2／3 和 v1 controller 原件保留。

当前静态结果为 [STATIC_CONTROLLER_V2_PASS_NOT_RUNTIME_EVIDENCE](static-check-final.json)。新 [binding](../bound-7511556b-4/binding.pre-commit.json)、[commands](../bound-7511556b-4/commands.json)、[controller diff](../bound-7511556b-4/controller.diff) 与 [metadata 安装回执](../bound-7511556b-4/metadata-installation.json) 共同绑定本版；后续只用 bound4，bound3 为保留的历史方案。

## 修正实际信号边界

v1 直接 `os.execvpe` Cargo，项目 900000ms timer 可能向 process group 发信号并升级。仅写“timeout 不算 K”不能改变这个行为。

本版复用 61 已用过的有限策略，固定来源见 [provenance.json](provenance.json) 与 `inherited-61-command.py`／`inherited-61-audit.py`（Git `021a6d84`）。外层项目 timer 为最大值 `2147483647ms`；内层 controller 以普通 `Popen`／poll 管理该命令 900s。

- 捕获本次 Cargo 和后代的正 PID、`ps lstart`、父 PID 与 cwd；不会把 ambient 进程加入清理范围。wrapper 的 start 仍沿用 61 的 `ps lstart` 秒级精度，fixture 自己的 owned 进程资源 proof 继续使用原生微秒 start；两者没有混称。
- 只有 timeout／interrupt 才考虑 TERM。每个 PID 在发送前重新核对 start、捕获父边及整条父链、允许且未变化的 cwd；PID 重用、reparent、cwd 漂移或无法确认时不发信号。
- 只存在逐正 PID 的 `SIGTERM`；没有 `killpg`、负 PID、SIGKILL 或信号升级。剩余和无法确认的对象保留为 INVALID 现场。正常 Cargo 退出后若仍有已捕获的 live 对象，记 INVALID，保持原件，不额外清理。
- 可用结果必须由 wrapper 产生实际 `command_complete`，记录真实 exit、`signals_sent=0` 及有限命令耗时。timeout／interrupt／残留／信号或 post-check 漂移没有可用的正常完成记录。

这仍是静态可审阅策略，不声称实际 timeout／TERM 路径已经演练。外层最大 timer 只是延后项目 runner 的通用兜底；本轮不运行该路径。

## 核对与授权

新 audit 同时核对原始 artifacts、source variant、root scope snapshot、实际 wrapper 完成事件，以及唯一目标捕获中的原 resource proof。通用 `TEST_FAILED` 标签不能单独支持 K。正常非零 Cargo exit 且实际精确目标断言失败可保留为 `BUSINESS_ASSERTION_FAILED`；未变异 baseline 失败不能继续测 mutant。compile／timeout／interrupt／scope／drift／fixture 失败为 INVALID。

新 binding 的 `runtime_authorized=false`，独占 Rust lease 和 compiler/cache 前检为空。另有默认拒绝的 `runtime-authorization.json`，由 root 在实际窗口一次性填写本组 exact FQN／variant；它被纳入 evidence inputs，同组 baseline／single／restore 期间必须保持原字节一致。单点与 FQN 的对应关系仍由既有 source-map 再核对，`p01` 不在允许的源变体中。

运行前还必须由 root 封定实际 receipt HEAD、确认唯一 Rust 使用者和 compiler/cache 前检。4GiB 是既有新 build 资源前检，不是用户新增审批；本轮不会因此运行或清理任何 target。

## 原件与静态交接

[previous-ignored-metadata](previous-ignored-metadata/) 保存更新前 10 份 metadata 原字节。新 bound 保存同一 293 份 source 清单、22000 私有文件／595 links 的清单与原 patch；安装前后逐项核对，只有 controller、audit、binding 和新增 root scope metadata 改动。整个 fixture 维持原字节。

[prepare_controller.py](prepare_controller.py) 只复制小型证明 metadata，重新核对现有 source/runtime 并生成 6 个新计划与 2 个 compare。`verify_static.py` 只做 AST／哈希／计划和默认 gate125 核对，不启动 Popen、ps/lsof、Rust 或 fixture。动作和初次稀疏准备错误见 [LOG.md](LOG.md)。

[documents-check.json](documents-check.json) 为项目入口的归档 SKIP（2 份显式 excluded），普通 archive hook 也不得因本包触发 Rust。提交后的真实 HEAD／hook 输出／clean、保持 false 的 seal 与默认 gate125 回执保存在本树 ignored `.metrics/measurement55/closeout-v2/`。
