# 票 63 恢复边界修复执行记录

1. 从 INT `9be731f64c6a071ef3530f75191894a29190d11c` 创建独立稀疏工作树 `codex/p1-review-fix63`。保留原始交付与主工作区。按 `implement-spec`、`ub-mode`、`tdd`、项目领域／测试约定读取原始发现、票 08／09／53／62／63 和两条相关 ADR。只用合成 Workspace、应用数据区和凭证。通过 APFS clone 准备锁定的 Node 和依赖。
2. 编写经真实 Review／Restore／RunManager 的十项回归，先在原产品上执行。首轮 `red` 因用例自身 Rust borrow 编译失败，单独留存。修正后 `red-2` 十项均命中业务断言，包含替换目录 Blob、Diff、误删与越界写。重建的 [RED 测试补丁](checks/red-2/source-tests.patch) 与回执的三个测试输入 SHA 完全一致。RED 使用系统 Node v26.8.2 运行 evidence runner，被测 Gateway 固定 Node v26.13.0／Pi 1.4.0。
3. RED 后核无 Cargo／Rust 编译进程、执行监督器、桌面测试或共享 target 锁持有者，交回首次独占窗口。静态实现根身份复核和目录句柄绑定。新增一条可空 `checkpoint_entry.object_identity` 迁移，旧记录仍按内容显示，缺身份时拒绝自动覆盖或删除现有对象。调整依赖父目录计划和写入结局核对。恢复的文件读取与基线使用同一 50 MB 上限。保持既有 wire 形状。
4. 独占窗口重新授予后运行 GREEN。首轮 9 项通过，真实 Run 用例在同一 TMPDIR 中碰到前一轮遗留的原目录名。将移走的合成 Workspace 放进独立 TempDir，保留首轮失败原件。第二轮十项全过。受影响控制组通过 114 项，6 ignored，包括迁移、历史 NULL、部分失败、正常目录恢复和手工解除遗留写入者。
5. 质量测量前补验普通目录在预检前替换被选中父项的顺序。`dependency-red` 证明预检冲突的父项仍会放行子项。按待确认／已过预检分开记录计划，只有成功回读出刚建立目录身份后才允许依赖子项写入。最终插桩目标的控制组包含此项，共 116 PASS、6 ignored。此前只编译的插桩回执另存，不充作最终覆盖。
6. 按协调者固定 tip 普通快进吸收 INT `fe807a395901c44abf5b24fb1e3ae25c4b49eef1`（tree `7f114138427427ed7eb0b23d6cfaed6004ed9734`）。快进前后的产品 WIP patch 与新文件 SHA 完全相同。新增上游产品文件只有 Tier A 资源脚本和对应测试，Rust 覆盖输入继续适用。
7. 在快进后的固定 HEAD 对两个实际 mutator AST 位点逐项测试。每次施加单文件变异，保存 binary SHA、项目 `check:evidence` 原件及比较报告。两个目标分别出现后写入替换父目录及误删同内容对象，均 KILLED。原样恢复源后核对产品补丁字节。
8. 正常快进吸收只含档案的 INT `60db17958cb9b65e3e9a4490fd3212e85e35c84e`。首个普通 hook 的协议、格式、类型、Clippy、Desktop 402 和 Gateway 48 通过，脚本 121／130。失败诊断指向 74 新夹具要求的锁定 Codex sidecar 未物化。通过 APFS clone 从已测的 74 私有树补齐，按锁定文件哈希和许可证路径核对。
9. 相同暂存树普通 hook 第二次 PASS，形成 `3e3bddc01690cf4b803bcb7a0ce7a2f5ee9c4c5d`。Desktop／Gateway／脚本为 402／48／130，Rust 996 通过、25 ignored。固定 Node v26.13.0 和 pnpm 12.16.1，Rust jobs 2、incremental 0、threads 4。保留两个正常提交检查原件及通过二进制 SHA。此时核对无运行进程或共享句柄后再次让出 Rust 窗口。
10. 在合成目录上确认 O_RDONLY 对只允许查找的祖先拒绝打开，原来可达的登记根仍应支持捕获、审阅和恢复。追加真实用例，包含 0111 Workspace 祖先以及可写但不可枚举的 0300 文件父目录。收到 Rust 窗口后普通合入文档 tip `5c343662`，WIP 测试补丁逐字一致。先保存该用例的业务 RED，再改用 macOS O_SEARCH 打开逐层祖先，仍保留 O_NOFOLLOW 和目录类型约束。实际枚举继续使用可读描述符。原十项边界和新增兼容用例共 11 项 GREEN，最终插桩控制通过 117 项、6 ignored。
11. 最终兼容修复普通提交 hook PASS，形成 `bf9a9d4fa3c63142a3b52c4f64c4aa0216d06a99`。Node 套件 402／48／130，Rust 997 通过、25 ignored。最终 GREEN 和插桩的 193 个输入逐项匹配提交内容。保存二进制 SHA、完整 HEAD／tree 和共享 target 句柄扫描，释放窗口后只做交付文档提交。
