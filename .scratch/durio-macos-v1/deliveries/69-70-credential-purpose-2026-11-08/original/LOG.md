# 69 / 70 本地修复记录

- 在 `dc1c5ec721864aa20ad4f5ea53d4cb59f3a1ede9`、tree `9bd62ac8aca8a1e3ac86e168d51d5a9ac2853973` 确认 INT 干净。建立独立 sparse 工作树 `codex/p1-repair70-credential-purpose`，产品源码全量。M1–40 在原位保留。
- 核对固定 Spec 第 2 项与 Standards 第 2 项。旧 Run 冻结上游但重读可被新用途覆盖的同名钥匙串项；无新秘密保存校验后释放同名锁；新秘密保存未校验旧值。
- 准备测试只改的 `red-test-only.patch`。沿用 HTTP 中继测试接缝、内存 CredentialStore、SQLite 临时故障触发器、合成 HTTPS 和项目证据入口。独立工作树 Node 和 pnpm 依赖与前次来源的锁文件及脚本一致，先等待串行 Rust 窗口。
- 取得独占短窗口，运行 `run-red.sh`。5 个固定用例都失败。首个 HTTPS 上游实收第二地址的 Bearer；SQLite 插入失败后旧 Run 返回 200，首端收到 1 次请求，重开仍显示可用；两条敏感设置及旧 token 跨用途失败分别命中。原始产物 `01-red/`、`red-binding.json`，释放构建窗口。
- 实施：原 service/account 保存版本化用途和秘密。设置提交前持同名锁、复核已知秘密。最终首发和重试检查用途。旧格式回退只用该引用最近保存的地址，现有不同引用的真实 Pi 冻结测试保持两个地址和真实认证分离。
- `cargo fmt --all --check`、`git diff --check`、`git diff --cached --check` 通过。`dryer --changed --threshold 0.8` 无候选。准备普通 hook 和同轮 coverage，等待共享 Rust 窗口。
- 恢复后封存旧 index tree 和 binary patch，反向恢复该 WIP 后 fast-forward 51 固定源 `639afe5b`，并使用 3-way 原样重放。脚本变量名 `status` 与 zsh 保留名相撞，命令在补丁实际应用后退出；检查未合并项为空，保留该次记录。13 个 51 独有产品路径、11 个 70 独有 WIP 路径逐字节一致。共享 `run_manager.rs` 无功能 hunk 重叠，`replay-verification.txt` 保留两方 diff。叠加测试树 `745a80d0`。
- 叠加候选以普通 pre-commit 启动 `pnpm check`。本轮暂存产品来源与精确工作区一致。共用目标目录独占、空闲约 32 GiB、Rust 4 线程、短临时目录、固定 Node v26.13.0。LLVM 和 Node V8 由同一测试轮采集。
- 普通 hook 一次通过并提交 `c1d5e72dc4866004564d4f6d440acc72ffa1acfd`。核对实际二进制及链接 SHA 后克隆到私有证据区，释放 Rust/密集验证窗口。只读导出原同轮 LLVM/V8 证据，无新增测试执行。最终来源与限制见 `RESULT.md`。
