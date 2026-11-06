# 票 59 修复整合核对

2026-11-06，本地合并；票 59 保持 open。集成起点 `172844f0757b70095f4bab4a9370d22961241dc1`；票树起点 `d6be880c810e7c285518d64765b4343c0ac5f08e`，产品修复 `8187b0ac692c7c18e59d65b032d7d50c5d5fffec`。两棵树初始均干净。

票树先以 `git merge --no-ff --no-commit codex/p1-remaining` 吸收集成分支，无冲突。合并提交 `b97881e54e4bedaff74b6218b60667e87cf1d416`。没有新增迁移或协议变更；未另行编辑总览、SYNC、其他票据或父票 47。未添加虚假 Co-Authored-By。

## 来源与原始证据

[source-audit.json](source-audit.json) 核对票侧 9 份、集成侧 6 份产品文件，合并树逐字节等于其所属来源。集成侧包括票 51／52 的 buffer、外部观察与文件树测试；没有覆盖票 59 平台／监督器改动。总览与 SYNC 逐字节等于集成版本。

[evidence-audit.json](evidence-audit.json) 核对协调者首次隔离 RED 与实施者的正式 RED、边界 RED、监督器退出窗口 RED 及适用基线的原始产物哈希和输入稳定性。协调者首次回执 Git 身份为空，提取来源 `0280ecfd` 与仅 `cfg(test)` 的差异仍以其原 README／diff 为准。首次失败实际断言为仍有运行成员 43，旧 `stop_group` 却返回 `Collected { forced: false }`。

十份手工 compare 在本次目录重新运行，均为 KILLED：grace／kill 精确截止、旧 OR／AND、EINTR、relay 最终判定、实际 Kill 事实、Owned 组证明、监督器等待调用与重核调用。原先不完整执行的 grace compare 重新核实仍为 INVALID，未追认。历史两个 gateway 布尔模式与两个 group 布尔模式的编译 INVALID、relay 超时、初次 hook 失败原文均保留。没有新增变异或重跑 fork 风暴变异。

未变的合成平台与监督器等待基线继续适用：`baseline-collection-final`、`baseline-supervisor-final` 的产品输入哈希等于当前源码。旧 `green-native-zombies` 之后曾补字段与断言，因此本次使用最终源码另跑原生用例。

## 合并树验证

- [native-zombies/receipt.json](native-zombies/receipt.json)：两个既有原生用例通过；核对 live、同组 zombie、错组、回收后不可作为退出证明。
- [supervisor-exit/receipt.json](supervisor-exit/receipt.json)：真实控制入口的 leader 内核退出窗口通过，实际 SIGTERM 与 `Collected { forced: false }` 均保留。
- [host-stop/receipt.json](host-stop/receipt.json)：19 通过、1 个既有人工 probe ignored；覆盖派发两种顺序、真实退出、后台 writer、孤儿写入占用、撤销、暂停交叉与持久化缺口。
- [pre-commit.txt](pre-commit.txt)：正常 hook 的完整 `pnpm check` PASS，含协议、格式、文档、类型、Clippy、Node 与 Rust workspace 测试；desktop 701 通过／16 ignored、平台 lib 32 通过、监督器原生 28 通过。其余 suite 结果见 [hook-summary.json](hook-summary.json)，没有失败用例。
- [merge-commit-input.json](merge-commit-input.json) 与 [merge-commit-result.json](merge-commit-result.json)：实际合并提交树等于检查前暂存树，双亲身份符合预期；hook 后产品源码哈希未变。[产品差异检查](diff-check-product.json) exit 0。

## 限制与归属

`wait_for_exit` 继续以独立两秒上限等待；已有 leader exit 不再等待。`confirm_owned_group` 只有 PermissionDenied、未回收自有 leader 已退出与整个组观测同时成立才提升为 Collected。真实 exit 本身不解除未知或残留成员的 Pending；宿主与终端的 `Err` 路径继续保持写入占用。进程组外 `setsid` 的既有范围限制保留。

检查前后 [orphans-before-tests.json](orphans-before-tests.json)、[orphans-before-hook.json](orphans-before-hook.json)、[orphans-after-hook.json](orphans-after-hook.json) 中，本树 PPID=1／cwd 清单均为空。这只证明该观察范围；没有清理任何未知进程，没有额外组信号、SIGKILL 或逐 PID TERM。

没有运行 ignored 人工 probe、原生界面、真实模型、真实 Keychain、签名或 TCC 验收；没有访问默认应用数据区。未推送、未合主线、未写 GitHub、未删除工作树。票 59 的接受与关闭交回协调者；本记录只证明本地整合及所列检查。
