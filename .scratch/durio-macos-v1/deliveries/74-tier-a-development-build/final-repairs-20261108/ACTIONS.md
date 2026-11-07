# #74 修复组行动记录

- 从干净 INT `dc1c5ec721864aa20ad4f5ea53d4cb59f3a1ede9`／tree `9bd62ac8aca8a1e3ac86e168d51d5a9ac2853973` 建独立 sparse 分支 `codex/p1-repair74-degrade-package-retention`。已对照 `1baa4951`，非 `.scratch/` 产品差异为空。最初 `--no-checkout` 留下 sparse 范围内未物化文件，按同一 HEAD 在自己的新树恢复后核对 clean。
- 读项目启动、部署、测试约定及固定候选的 Spec／Standards 发现，范围限监听失败降级、真实 bundle source 核验、运行期日志清理。无迁移。
- 从本机 store 用 `pnpm install --offline --frozen-lockfile` 重建 207 项依赖。从 74 资产树以 APFS clone 取 Node／Codex，复制前核对相同 `runtime-lock.json`，复制后固定 Node 的 `fetch-sidecars.mjs --verify-only` 通过。
- 先写三个入口回归。Host 走产品组装和注册，既有 Run 与 Workspace 由合成核心库提供，凭证只存在内存替身，Gateway 为固定 Node 上的真实脚本。日志测试在 Host 已启动后设物理 mtime、推进测试时钟。Stage 走两次实际 CLI 入口，将 `Helpers/node` 映射改为已在候选中的另一个 Mach-O 并更新清单。
- 暂未运行共享 Rust／密集 Stage 检查，等待协调者串行窗口。Stage TypeScript 只作轻量格式与类型核对，已通过。
- Stage 独占窗口：原入口 RED `TEST_FAILED`（改映射并更新清单后 `--verify` 实际 0，期待 1），改为验同一布局生成器的预期结构；同用例 GREEN `PASS`，原始映射通过、改写映射拒绝。同次保留 `stage-green.lcov.info`，`tauriConfig` 3 次、`verifyStaged` 2 次。Prettier 和 Tier A TypeScript 通过。Stage 窗口已释放。
- Host 独占窗口取得两项有效 RED。真实 `supervisor.sock` 目录使 Host 返回控制 socket `Operation not permitted`，运行中七天外 mtime 三类归档仍在。该保留用例的开发 supervisor helper 位置不存在，隔离自检原始诊断保留；Host 已就绪、Gateway 已连接固定 Node/Pi，失败断言是归档仍存在。正常真实 Supervisor 启动由组合检查现有 `the_host_checks_isolation_once_at_startup_through_its_supervisor` 等覆盖。
- 绑定实际平台编译源与测试链接 SHA，释放唯一 Rust 窗口后应用两处 Rust 实现。静态 `rustfmt --check`、`git diff --check`、范围内 Dryer 0.8 无重复。未编译实现，等 51+70 最新验证组合后仅做一次必要 GREEN/normal hook。
- 校验 8 文件 WIP 原字节后，在本树快进至 51／70 已验证产品 `c1d5e72d`，三方重放 #74 无冲突。保留 70 的共享秘密集合。把已有启动失败的进程回收移到 `fail_run_startup`，保持顺序与原失败详情。
- 组合目标 GREEN 3/3，包含两个新 Host 回归和真实监督器启动隔离自检正控／缺 helper 负控。绑定 Desktop、Supervisor 和各自的真实 platform extern，保留原始收据与 LLVM profile。
- 首次普通提交 hook 停在本组新测试断言的 Clippy `cloned_ref_to_slice_refs`，保留原始失败与暂存身份。仅改为同文件的 `std::slice::from_ref` 写法，复跑普通 hook PASS 后提交 `4b4e0db9`。保留运行中的同轮实际二进制私有副本并释放共享窗口。
- 初次归档脚本错误预期早期 Stage 的全部输入继续相同，实际 `packages/protocol/src/index.ts` 随 51 变化。保留旧记录，最终绑定显式记录此漂移。Stage 核验由最终普通 hook 同一用例重新通过，最终质量来自该 hook 的 Stage V8 原始 profile。
- 从同次通过 hook 的 8 份 Rust LLVM、27 份 Stage V8 导出 LCOV，新增／变更产品函数 CRAP 最高 8.0，范围内 Dryer 0.8 无候选。`git diff HEAD^ HEAD --check` 通过，本树 clean，票 74 等独立整合、受影响复审和原生验收。
