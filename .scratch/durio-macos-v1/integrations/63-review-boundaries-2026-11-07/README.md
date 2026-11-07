# 53／62／63 Workspace 恢复边界整合（2026-11-07）

[Spec 1](../../deliveries/p1-coordinator/review-7dfd-20261107/spec.md) 和 [Standards 1–2](../../deliveries/p1-coordinator/review-7dfd-20261107/standards.md) 的修复已整合，待受影响独立复审。[53](../../issues/53-change-batch-baseline.md)、[62](../../issues/62-version-bound-review.md)、[63](../../issues/63-checkpoint-restore.md) 均保持 open。[实施结果与原件](../../deliveries/63-checkpoint-restore/review-repair-20261107/RESULT.md)

- 写前基线、正常批次结算和人工解除遗留写入者的结果捕获都打开登记的 Workspace 对象。根失效时保存捕获缺口，替换目录内容不进入 Blob。审阅保留历史基线，磁盘侧报告不可读，旧根上的接受请求失效。
- 恢复的预检及写入前复核同时核对当前版本和检查点的对象身份。第 **37** 条迁移仅在末尾增加可空 `checkpoint_entry.object_identity`；前 36 条 SQL 原字节不变，协议仍为 v11。旧记录保留 NULL 和历史读取；没有身份依据时，自动恢复不能覆盖或删除现有对象。已确认不存在的目标仍可在核对过的父路径恢复。
- CleanOnly 的子项依赖选中父项实际恢复成功，并重新绑定父项刚建立的目录身份。父项冲突、失败或被替换，子项不写；独立无冲突项继续。捕获与恢复经目录描述符逐层 `O_NOFOLLOW`，实际文件读取、临时对象、发布和删除使用已绑定的父目录。祖先用 `O_SEARCH`，实际枚举用可读描述符，保留可达但不可列出的祖先和父目录。
- [票 09 恢复第 5 条](../../issues/09-file-git-recovery.md#answer) 的残余适用：在同一个已绑定父目录，最后一次叶对象核对与系统调用之间仍可能有外部写竞争。逐项按实际回读报告，整批预检没有跨文件事务保证。设备号变化可令保存的对象身份无法确认。

## 来源与传入证据

- 集成 `codex/p1-remaining` 由 `5c343662173764afa81ce62dc9aa769fd93773da`（tree `e336618e4ab08b835fd044a3e8a299bd3a08d046`）经普通 `git merge --ff-only --no-stat` 快进到 `7188f15470de692ba7a0cd9d90e3c868f84f1908`（tree `c96eb8efdf6ed1c8025b40abd53253e35ed8eff4`）。来源 `codex/p1-review-fix63`，worktree `/Users/nineofour/.codex/worktrees/durio-p1-review-fix63/Durio-desktop`。来源正常合并 `fb07196e55e15f369a3a57e33be5cc58cc12b686` 保留首产品 `3e3bddc01690cf4b803bcb7a0ce7a2f5ee9c4c5d` 和原 INT 两条父边。两树快进后均干净。[快进原始输出](fast-forward.stdout.txt) · [回读](fast-forward-audit.json)
- 传入 178 路径（155 增、23 改，共 3,841,188 字节），含 23 产品文件、154 交付文件和票 63。逐项比对 Git tree、两侧 index 与实体 SHA-256、文件权限：112 份 `0644`、66 份 `0600`；归档目录 5 个 `0755`、16 个 `0700`。从实测最终产品 `bf9a9d4fa3c63142a3b52c4f64c4aa0216d06a99`（tree `aa8d732cdc9355b6273f81a0ed7cc961b9a14034`）到快进结果，366 个非档案 tree entry 的 Git mode 与对象相同。来源私有运行时与证据 worker 原处保留。[逐路径、回执及源绑定核对](evidence-audit.json)

## 复用检查

- 16 份回执及 48 份原始计划／stdout／stderr 的 SHA-256 和执行结局一致。首十项 RED 的 192 个输入里仅三个测试文件异于固定 pin；使用归档补丁重建三份输入，原始输出均在对应行为断言失败。CleanOnly 追加 RED 的父项预检冲突后确有子文件被写入后来普通目录，193 个输入中只有 `restore.rs` 异于首产品；此处保留 WIP 回执。`0111` 兼容 RED 的 193 份输入可由合并父提交加单个测试补丁精确重建：合法结算捕获结果为 `None`，预期为已捕获文件。首轮 `E0382` 借用编译失败、首轮 GREEN 的 TMPDIR 同名非空目录失败都单列。
- 最终 GREEN 11 项、LLVM 控制组 117 项通过／6 ignored，均以 193 份前后稳定输入逐项对齐最终产品。原始用例包括恢复正常路径、部分失败、旧库升级及历史 NULL、真实 Gateway 和人工解除遗留写入者。质量报告列出 56 个变化生产函数 CRAP < 10，最高 `restore::publish` 9.2362；Dryer 唯一重复候选是未改的 Store 查询包装。两处实际 AST 单点变异从首产品源重建，与同测试的原始失败诊断对应。变异结论归于 `3e3bddc0`，最终 `O_SEARCH` 改动以自己的 RED／GREEN／插桩输入为依据。[质量和适用范围](../../deliveries/63-checkpoint-restore/review-repair-20261107/QUALITY.md)
- 普通产品提交的 `pnpm check` 已实际通过。末次暂存树与产品提交树一致；从原始输出回读 Desktop 402、Gateway 48、脚本夹具 130、Rust 997 通过／25 ignored（其中桌面 Rust 865 通过／21 ignored），各套件零失败。首轮缺固定 Codex 资产导致脚本 121／130，补齐锁定资产后相同暂存树通过，失败原件保留。保存的二进制摘要仅作来源证据，未读取活动 shared target。整合仅运行维护文档的普通提交 hook；没有重跑 Rust、full、原生或仍适用的检查。[产品 hook 原件](../../deliveries/63-checkpoint-restore/review-repair-20261107/checks/normal-hook-search/stderr.txt) · [整合文档 hook](docs-hook/result.json)

既有关闭和验收记录按各自候选保留。本次保持三票开放，后续核对受影响入口及交叉门控；原生产品、真实服务、Keychain 和签名仍按各自验收范围处理。47／76 的接受由用户决定。
