# 85def 同步结果

第一阶段切换至 `85defb3ad6492353170bc7bbddfbba4379a80fb9`，随后正常快进至下述 65935。分支为 `codex/p1-72-user-release-integrated`；原分支 `codex/p1-72-user-release` 仍指向 `fcf0edca41ed2eb68110fc48cdb3251eed3a45ac`，没有强移、重写历史或本票代码提交。本记录续接同步前的 `SYNC-PREP.md`，其原字节保留。

## 实际合并与恢复

协调者明确授权在同一工作树用 Git 内建三方切换保留 WIP，随后创建新集成分支。执行前确认空索引、全部 manifest 哈希，以及 incoming 不会覆盖新增文件。`git switch --merge --detach 85def…` 自动合并 10 个重叠文件；唯一冲突是 `store.rs` 的迁移数组。

首次手动冲突解析误用带 DOTALL 的贪婪 header 正则，吞掉价格迁移，导致 M35 空字符串。校验实际失败；但当时 JS 编排没有检查 exec 返回的 `exit_code`，错误地继续了后续 helper 编辑、store 暂存及新分支创建。此错误未运行数据库、Rust 测试或产品；不能把当时分支/暂存操作当成验证通过。原失败、stage 1/2/3 快照及同步前 patch/tar/manifest 保留，不回写历史。

修复只重建迁移数组：从固定 85def 取前 35 个原始字符串，再追加 stage 3 中本票原 SQL 字符串为 M36，保留数组外三方合好的内容。后续依赖 exec 的编排显式检查 `exit_code === 0`，非零立即停止。一次额外静态检查曾误以 `\n];` 寻找数组结尾，读取了数组以外字符串而失败；随后以既有 `pub struct CoreStore` 边界取迁移数组，未据此更改正确 SQL。

独立静态核对 `scripts/verify-sync.py` / `sync-prep-1/post-sync-verification.json` 通过：

- 原 234 个源码/交付文件全部从固定 base + 受保护 patch，或受保护 tar member 重建并匹配原 SHA/字节数；200 个原交付文件在当前树也仍原字节。
- M1–M35 每个 raw literal 与 85def 完全相等，前 34 条也与原本票快照完全相等；M36 raw literal 与原本票 SQL 完全相等。
- M35 SQL SHA `f686c79a6d622d9fabfe0158fe02c3e711015ab82daf2150d84a9deb15bb2a68`；M36 SQL SHA `8961d73852996b3c68c2778bf081c8fb7ead6762849cf03ceb38719d50154e30`。
- 原分支 ref 未动、当前新分支 HEAD 正确、无未合并项；当时仅 store 已暂存，且索引和工作树文件完全一致。其余代码仍是未提交 WIP。

旧库夹具在撤掉服务身份/价格 schema 前，先经 cfg(test) helper 撤掉本票四个视图和空表。单独测试 M35→M36 时只撤本票 schema，并从迁移内容查找前一版本，避免硬编码序号。原价格 M35 与 75 的身份/价格读取代码保持。

## 检查和后续条件

`checks/frontend-integrated-1`：前端 334/334 PASS；`checks/typecheck-integrated-1`：workspace TS typecheck PASS。命令显式进入 app 并直接运行 sidecar Node，不调用根 npm test 或 Rust。

静态审阅修正 commit-before-memory-release 测试的观测：确认线程在测试闸门持有 recovered_holds，UI 查询按 held→store 顺序应等待；夹具改为通过公开 CoreStore 读取已提交事实，仍以真实 WriteCoordinator 检查下个 writer 未取得 lease。产品锁顺序未改变。另将 `canConfirm=false` 的提示包含“占用尚在恢复”，避免把尚未取得 lease 一概说成对象已变化。这两项在上述 TS 全套检查后发生，UI 定向结果另存新记录，Rust 边界用例待窗口。

`checks/ui-integrated-1` 6/6 PASS，绑定提示修正后的源码；相关 8 个 TS/TSX 文件的 Prettier 检查通过。生成协议文件的新增行仍有 generator 原样的尾空格，`git diff --check` 因此没有通过；生成物待独立 Rust 窗口重新生成/核对，不手工调整生成格式。

协议生成、Rust 定向/覆盖、zero-signal spy、原生守卫编译与 GUI 均未因同步而执行。必须等待协调者安排；最终 full 还须基于 59/68 的最新集成候选。当前 native source overlay 仍是同步前的准备副本，不能声称已与新候选绑定。

## 后续短协议窗口

协调者授予短协议窗口后，`protocol-gen-integrated-1` / `protocol-check-integrated-1` 均 PASS，4/0/2。生成 TS SHA 为 `a926701fecee03d8bb0fb5e7597908b33bf4e005ac21f11de5e34d240441e962`；4 个 app 新类型和两个可选 userRelease 字段，control 11 未变。来源绑定见 `checks/protocol-integrated-binding.json`。随后 `typecheck-integrated-2` PASS。窗口已释放；Host/Rust 定向/覆盖、spy、原生构建/GUI 仍未新增执行。

## 59 整合后的正常快进

协调者固定 `65935cf00aea828eb946e307f59759d091f88335` 后，核对从 85def 进入的产品只变 `crates/platform/src/group.rs`，与 33 项本票 WIP、索引和新增文件无重叠。保护包之后的唯一源码增量是已说明的 deferred-COMMIT 失败夹具，先保存完整源码及相对保护包的差异。随后执行正常 `git merge --ff-only`，没有重做价格迁移三方合并。

当前 HEAD 为 65935，分支名称不变。`sync-65935-preflight-1/verified.json` 证明：365 个同步前保护文件逐字节不变，含旧 200 份交付；store 暂存路径和 blob 不变、原 fcf 分支 ref 不变、无未合并项；M1–M35 每个 raw literal 与新 HEAD 相等，M36 与本票原 SQL 相等。没有 Rust/Host/数据库/GUI 运行。68 整合及后续实际检查继续由协调者安排。

## 68 整合后的正常快进与实际检查

随后按授权正常ff至 `ee47848f95a3a4e659c269df0ac9d7031f0c43de`。incoming产品只有verificationView.ts与测试，与本票WIP无重叠；429项保护内容、索引、原ref、前35条迁移和M36逐字节核对通过。详细数据在 `sync-ee478-preflight-1`。cargo fmt只改变本票新Host测试文件，未改SQL；代码输入在编译前固定，运行中不再ff。

首次实际LLVM编译与前84项通过，后因旧driver零命中停止。补测有子串范围错误，重复20 Restore、额外3 BlobStore；原错误和范围违约保留，不称为精确补测成功。按真实集合共有128次PASS执行、108个唯一PASS，105个预期唯一均已命中，6唯一ignored；离线合并和字段/函数归属见 `checks/rust-coverage-merged-1/combined.json` / `rust-quality-integrated.json`。没有新产品源修复，当前代码仍未提交；spy/native/full分别待排。

## 最终 metadata 同步

按root固定最终tip正常FF至a54f5b3a4ae518d273c2644070e9279c3777631e；incoming327项均在.scratch，无产品改动，与所有WIP/新增文件无路径重叠。先保护源码/索引patch并APFS克隆完整交付，再逐项回读1124个文件原字节，store索引blob、原fcf分支ref与无未合并状态不变；前35条migration raw literal每项等于incoming、M36 raw literal等于原SQL。manifest/核对见sync-final-a54f5b3a-1，完整本地保护包在target/72-user-release-final-sync-1。运行中未切换source；正常完整hook后另记实际结果。
