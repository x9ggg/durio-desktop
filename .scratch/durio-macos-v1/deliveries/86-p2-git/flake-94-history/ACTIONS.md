# 行动日志：票 94 历史分页偶发失败

1. 读 testing／environment／orchestration、CODING_STANDARDS 与执行契约「受阻时」「ub-mode 具体要求」：确定重型命令经 heavy.sh、夹具缺陷以修前／修后循环作证。
2. 在主 checkout 建 worktree `.claude/worktrees/86-flake-94-history`（分支 `fix/86-flake-94-history`，起点 `e38975556`）；从 INT 树 `cp -a` sidecars（`diff -r` 一致）。磁盘 96 GiB 可用。
3. 读四份失败日志：两次在夹具的第 111／120 次提交报 `could not parse HEAD`，两次在读取时 `object not found`。两种都意味着 HEAD 指向的提交对象不存在，且第一种发生在 Workspace 打开之前，产品代码尚未参与。
4. 排查进程级共享状态：仓库内没有 `set_var`／`set_current_dir`；夹具清除全部 `GIT_*` 变量、隔离 HOME 与全局配置；git 生效配置只有仓库本地项。
5. 先构建修前测试二进制并单跑 30 次（1/30 失败，`could not parse HEAD`），确认能在本机复现。
6. 绕开 Rust 做纯 git 复现：8 并行 × 40 轮的 121 次空提交，3/320 失败。保留失败仓库检查：reflog 记录该提交已创建，对象已被删除，目录里有 3 个 pack（含 cruft `.mtimes`）与 multi-pack-index → 有后台维护在写。查 `git help config`：`maintenance.auto` 默认开、`maintenance.autoDetach` 脱离后台、几何重打包与 loose-objects 阈值默认 100。
7. 可证伪对照（每组 320 个仓库）：默认 1 个 fsck 丢对象；`autoDetach=false` 0 失败（9 个被打包且完好）；`maintenance.auto=false` 0 失败、0 打包。结论：脱离的维护进程与后续写入并发是根因。
8. 修复：`command_at` 加 `GIT_CONFIG_COUNT=1`／`maintenance.auto=false`。选 auto=false 而非 autoDetach=false：去掉夹具里的额外写者，对象布局确定；放在 `command_at` 一处，覆盖夹具驱动的所有仓库。
9. Rust 证据：修前二进制 8 并行 × 25 轮 5/200 失败（两种现象都有）；修后 8 并行 × 50 轮 0/400。
10. 经 heavy.sh 正常完整 hook 提交 `e97815f07`：`pnpm check` PASS，Rust 1258 passed／0 failed／26 ignored。
11. 写本交付说明，并在票 94 Comments 追加记录（State 不改）。
