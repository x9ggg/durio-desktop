# 59 强杀后退出观察：独立整合审计

本轮可按已验证产品整合。来源固定为 `640bfe4a140bc44b5f4fb29c9d91b4537aee1726`，代码提交 `b16f50f0759a8bd1372b732fce856c89b771fb6d`；集成输入 `85defb3ad6492353170bc7bbddfbba4379a80fb9` 是来源的真实祖先。独立 merger 分支为 `codex/p1-merge-59-bounded-observation`，原 `codex/p1-fix-59-group-eperm` ref 保持来源提交。本目录的归档提交通过普通 git commit hook 后，使用正常 `git merge --ff-only` 前进集成分支；实际提交和 FF 回执保存在来源树父目录 `group-eperm-merge-59-receipts/`，交协调者回读。

## 范围与原件

独立核对后的产品差异仅为 `crates/platform/src/group.rs` 的 `forced` 及新增 `wait_to_poll`：实际尝试 Kill 后，PermissionDenied 只在既有 kill_ends 内只读重试；未知期间不追加信号，到期保留 Unconfirmed 和 forced 事实。Kill 前、非权限错误、Recorded 身份不符保持即时失败；身份重新可见后仍走既有校验。Session 继承同一循环和其原预算，confirm_owned_group 未追加等待。

新增三个合成测试并扩展既有 Stubborn 与预算行为用例。来源相对集成输入的原有文件只改 group.rs 和 59 票；其余 17871 个原有文件保持，252 个新增文件全部属于本轮原始诊断归档。README、SYNC、map 与协调者状态保持。来源所有 252 份归档文件及 SHA-256 见 [source-files.json](source-files.json)；外部最终 docs 提交的四份原始回执已逐字节复制到 [source-final-docs/](source-final-docs/)，原件不移动、不删除。

## 审计与证据适用性

[首次审计](AUDIT.json)保留 57 项中的 56 项通过及一项 FAIL；失败源于审计错误地要求 08:39 未编译的准备快照与 09:00 实际合成 RED 的完整源码 SHA 相同。准备快照为 73e4c9f7，实际 RED 输入为 e53f7555，实际 GREEN 与已归档 native-green-group 全文为 b96a2516。没有保存实际合成 RED 的准确完整测试源码，因此撤回“合成 RED/GREEN 只有产品不同”的未证实推论；保留真实失败原件和输入哈希，不补造快照，不重新跑旧 RED。协调者已明确接受该限定。

[后续绑定核对](BINDING-FOLLOWUP.json)确认真实 C RED 的 group.rs 全文 SHA 为 afea3aca，与原 Git 676479fe 全文完全相同；真实 C GREEN 全文与归档 b96a2516 完全相同。两次 C 源码、原生夹具二进制与宿主探针字节一致；GREEN 产品 prefix 与当前最终源码及实际 coverage 相同。因此采用完整绑定的真实 C 原实现→修复链、现行 normal full、coverage 和三项正式 mutation 作为本轮接受依据。[最终审计](FINAL-AUDIT.json)与首次 FAIL 分别保留。

27 份原始检查回执的 81 个 artifact 哈希全部匹配，记录内输入前后稳定；不将所有历史检查自动称为当前输入相同。C 探针真实经过 Supervisor/Stop1500ms，ready 的 RSS、启动时刻、组号和 cwd 完整绑定，RED 唯一失败是 Pending/EPERM，GREEN 为 Collected forced=true；原 SIGTERM15、退出及停止写入断言、正常回收和无额外清理信号均成立，见 [native-observations.json](native-observations.json)。原无限 writer hook 缺具体 PID，仍不能追认其精确退出时点。

用当前 `check:evidence compare` 只读重核原始材料：删除预算 clamp、guard &&→||、guard <→<= 的三项正式比较均仍为 KILLED，失败归属为预算用例的实际断言；原 mutant 为 exit101、非超时。首次两份 timeout30/180 不同的比较仍为 INVALID。工具两个 K 标签没有逐点 stdout，保持其限制；Bash 600MB 尝试仍为 INCOMPLETE，不当作有效 RED。最后恢复的六例 PASS 输入 SHA 与当前 091a9e77 全文相同。

实际 platform lib-test harness 的 20 个 group 用例通过，harness/LCOV/wrapper 的哈希匹配；覆盖运行 09:08:26.105Z–09:08:28.168Z，晚于 sweep ranges 09:08:06.167Z 结束，实际无重叠。forced CRAP9/100%、wait_to_poll CRAP1/100%，dryer0.8 无候选；未触及 Session 函数的未覆盖指标及测试函数 N/A 保留其原义。

## 当前完整门禁复用

全部 299 个非 `.scratch/` 跟踪文件与已检代码提交完全一致。正常 full-hook 的暂存路径与代码提交 249 个路径一致，提交树严格为 `731c69ba99fe6692f06a6aeda0ba2ea2755c92dc`，group.rs 源 SHA 为 `091a9e7715985a2acbdacfe377e63536003e323c5f1ab1d5892d8d4b473a2ad4`。原 stdout/stderr 哈希、PASS 对象、全部 Rust 结果和两个原真实 writer 用例逐项匹配。

复用 frontend326／Gateway48／fixture106，desktop775／0／18ignored、platform lib36／0、supervisor30／0及其余 workspace 零失败；格式、受维护文档、类型与 Clippy 亦在同一正常 full-hook 内通过。来源最终 docs 提交的正常文档 hook PASS 和实际树绑定也已核对。当前 merger 只增加归档，不改产品、依赖、配置或测试，不重跑 full/Rust。归档提交运行正常文档 hook；无受维护内容被选择时如实保存 SKIP，不称其为额外 full PASS。

59 保持 open，接受与关闭由 root 完成。没有操作其他票、push、GitHub、main、真实模型、Keychain、签名、TCC、默认应用数据、GUI，也没有清理 target 或证据。68 prepared ref 与所有来源原件保持；唯一集成写权在交接后归还 root。
