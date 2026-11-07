# 59／64／65／66 终端与服务生命周期修复整合（2026-11-07）

[Spec 3–5](../../deliveries/p1-coordinator/review-7dfd-20261107/spec.md) 与 [Standards 3](../../deliveries/p1-coordinator/review-7dfd-20261107/standards.md) 的修复已本地整合，待受影响独立复审。[59](../../issues/59-revoke-and-stop-tree.md)、[64](../../issues/64-interactive-terminal.md)、[65](../../issues/65-development-server.md)、[66](../../issues/66-background-job-handoff.md) 保持 open。

- 删除 Workspace Permission Rule 与终端最终读取授权、登记、派发共用终端实例表锁。删除先提交时，新实例按删规则后的权限启动。派发先发生时，宿主停止已登记的依赖实例，即使停止请求记账失败也拒绝新 stdin。回归分别核对外部合成目录的字节和已派发实例的停止结果。
- 新建终端在请求入口捕获 Workspace，重启捕获 Terminal Session 的原 Workspace 和旧实例。最终派发重验登记的根目录。条件插入只在会话末项仍为该旧实例时成功。并发重启夹具扣住两次监督器握手，核对只有一份新实例真正执行。切换 Workspace 的独立回归核对相对路径留在原根。重启后旧实例拒绝输入。
- Agent Stop 在最终工具派发点复核具体实例的 Run 归属，停止登记与用户 Keep 互斥。Keep 先提交时作业仍应答，旧 Run Stop 被拒。Stop 先登记时 Keep 被拒。停止结果仅在实际退出及进程组收束均确认时返回 exit 0。Pending、Lost 或结果尚未入账均返回 exit 2，迟到的真实结果继续保存。[实现与行为原件](../../deliveries/64-interactive-terminal/review-7dfd-20261107/RESULT.md)

## 提交与档案

- 集成分支 `codex/p1-remaining` 从 `5d049b58bb227e990ed011771d55d10cba99efa2`（tree `c856b1e8f7ae92f94bdda56ffbf204034403c864`）用普通 `git merge --ff-only --no-stat` 快进至来源 `d0126703945a397fde4d043ea0bf0043e7348013`（tree `562a3cda2fd83aac66b90f7859753e5532047359`）。来源为 `codex/p1-review-fix64`，worktree 为 `/Users/nineofour/.codex/worktrees/durio-p1-review-fix64/Durio-desktop`。快进后两棵树均干净。[快进原始输出](fast-forward.stdout.txt) · [回读](fast-forward-audit.json)
- 产品 `aca3edff6cea09cf51a3705742b3c4535b68e74f` 的父提交是快进前 INT，tree 为 `287fe3de43273b665f5a538f34a049965dc86668`。13 处产品路径均在 Rust 宿主与测试内。迁移和 IPC／Gateway wire 原字节沿用。来源归档到快进后 INT 的 368 个非档案 tree entry 与实测产品的 Git mode 和对象一致。
- 191 个传入路径共 2,102,731 字节。13 个产品路径、177 份交付文件（含 167 份原始材料）及票 64 的 Git blob、两侧 index、实体 SHA-256 和权限逐项核对。42 份文件恢复为来源 `0600`，148 份为 `0644`，插桩脚本为 `0755`。29 个交付目录权限一致，其中 16 个为 `0700`。来源工作树、私有运行时和变异 worker 原处保留。[逐项审计](evidence-audit.json)

## 核对和复用的验证

- 9 份回执及 27 份原始计划／stdout／stderr 的哈希、测试名及结果已回读。使用私有 Git index 和对象目录，从 `9be731f64c6a071ef3530f75191894a29190d11c` 重建 RED 的 200 项稳定输入，与协调者原审计一致。其中 10 项来自保存的夹具补丁、190 项与基点相同。实际 10 项业务断言失败，Stop 先登记的正控通过。原 WIP 补丁可重建 GREEN 的 200 项输入，11 项均通过。新建测试的快照及权限核对相符。精修补丁只改一份测试输入，反向应用回到原 pin，应用至 `5d049b58` 的三方结果精确等于产品 tree。[协调 RED 核对](../../deliveries/p1-coordinator/review-7dfd-20261107/root-64-red-audit.json) · [实施日志及原件](../../deliveries/64-interactive-terminal/review-7dfd-20261107/LOG.md)
- 6 个语义变异均以原基点 GREEN 为基线。独立核对改动、回执和对应失败用例后均为 canonical KILLED，反向补丁恢复原 WIP。4 个自动位点中，3 个实际触发错误拒绝合法重启。归属位点首轮虽被工具标为 KILLED，失败发生在夹具定位，保留为 INVALID。精修夹具从真实 Start ToolCall 和工作台列表定位服务，单点正控通过，归属变异使拥有服务的 Run 实际 Stop 返回 exit 1。工具缓存输出保留。变异涉及的 3 份产品源码在组合候选字节一致，适用范围限于所选位点和实际测试。[语义变异原件](../../deliveries/64-interactive-terminal/review-7dfd-20261107/raw/mutations-summary.txt) · [首轮归属夹具](../../deliveries/64-interactive-terminal/review-7dfd-20261107/raw/mutator-auto-runs/run.iT8imR/outputs.txt) · [归属单点复验](../../deliveries/64-interactive-terminal/review-7dfd-20261107/raw/mutator-owner-runs/run.DfZrpF/outputs.txt)
- 组合候选插桩邻接回归 82 项通过，覆盖全部 11 项目标入口。回执 202 项输入前后相同，201 项与产品提交逐 SHA 绑定，另 1 项与归档的插桩脚本一致。LCOV 留存覆盖 5 份宿主文件；42 个触及函数的 CRAP 都低于 10，最高 8.1。Dryer 阈值 0.8 下只报 main.rs 的既有重复。[LLVM 回执](../../deliveries/64-interactive-terminal/review-7dfd-20261107/raw/coverage/receipt.json) · [覆盖原件](../../deliveries/64-interactive-terminal/review-7dfd-20261107/raw/coverage.lcov.info) · [CRAP](../../deliveries/64-interactive-terminal/review-7dfd-20261107/raw/crapper-changed.txt) · [Dryer](../../deliveries/64-interactive-terminal/review-7dfd-20261107/raw/dryer-final-0.8.txt)
- 普通产品提交的 `pnpm check` 退出 0。前端 402、Gateway 48、脚本夹具 130、Rust 1008 项通过，Rust 25 ignored。各套件零失败。桌面 Rust 876 通过、21 ignored。完整 hook 记录的暂存树与产品提交 tree 相同，实际桌面测试二进制 SHA-256 为 `046cfecc59f61f682fa38750e911e6570835203e71a83092418c95c480ddebe4`。本轮核对归档的二进制摘要与原始运行记录，并执行普通文档提交钩子。Rust 与完整产品检查复用注明范围的既有证据。[产品提交原始输出](../../deliveries/64-interactive-terminal/review-7dfd-20261107/raw/full-hook.txt) · [二进制回执](../../deliveries/64-interactive-terminal/review-7dfd-20261107/raw/full-hook-binaries.sha256) · [整合文档钩子](docs-hook/result.json)

受控证据覆盖本机 Seatbelt、合成 Workspace、固定 Node／Pi、假上游和有限进程组。原生 GUI、真实 Provider／Keychain、Tier A、签名、TCC 与默认开发数据仍按各自验收范围。Spec 2 由 ToolCall 派发组跟踪。47／76 的接受和关闭由用户决定，GitHub 待同步。
