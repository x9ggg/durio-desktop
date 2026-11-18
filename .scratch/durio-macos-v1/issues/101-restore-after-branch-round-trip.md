# 101：切换分支再切回后，内容与批次结果相同的文件可以恢复，原因文字如实

ID: 101
Type: task
Status: needs-triage
State: open
Assignee: none
Blocked by: none
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-18 本地新建；远端恢复并获授权后创建真实映射）
Updated: 2026-11-18

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其范围、领域契约、测试接缝与授权边界；编号为本地编号。本票是 P2 Git 原生界面验收后的跟进票，不影响 87–100 的接受与 P2「Git 操作面」行的结果。

处理顺序：第 1／9。协调者推荐的处理顺序，用户 2026-11-18 回复「9 条都开票，按你推荐排优先级」批准。编号即顺序。

**现象：** 批次捕获后切到另一分支再切回，文件内容与批次结果相同，整批拒绝（恢复）仍「整批暂缓」，原因写「冲突：结果未确认：读取失败：路径上的对象已被替换」。读取其实成功了；被拒是因为 `git checkout` 换了文件对象，`apps/desktop/src-tauri/src/restore.rs` 的 `confirmed_version` 在内容版本一致但对象身份不同时返回 `unconfirmed("路径上的对象已被替换")`。效果是切过分支的文件都恢复不了，用户看到的原因又指向一次没有发生的读取失败。

**来源：** [P2 Git 原生验收记录](../deliveries/86-p2-git/native-20261118/README.md)的观察；证据在 `/Users/nineofour/Durio-artifacts/p2-git-86/native-20261118/`：part3b 场景 9 第 3 步第一次尝试（`ax/s9-3d-restored.tsv`、`s9-3d-disk.txt`、`shots/s9-3c-precheck-main.png`）。

## Acceptance criteria

- [ ] 恢复被对象身份拦下时，原因文字不再出现「读取失败」，如实说明是路径上的对象被替换过。
- [ ] 内容版本与批次结果一致、只有对象身份因分支切换而不同的文件，恢复时的处理符合裁定结果（见「待裁定」）。
- [ ] 对象身份不同且内容也不同的文件，仍按冲突暂缓，既有恢复用例不回退。

## 待裁定

对象身份校验是 P1 的既有规则。票 91 写「文件版本与批次结果版本不符时…按冲突处理；HEAD 不同本身不构成拒绝理由」，没有说内容相同而对象被 checkout 替换时怎么办。两条路：A 内容版本一致即可恢复，对象身份只作提示；B 保持暂缓，只改原因文字并给「仍然恢复」的确认。协调者建议 A 仅限普通文件且内容哈希一致的情形，其余保持现状。

## Scope and verification

按 [docs/agents/testing.md](../../../docs/agents/testing.md)：行为变化先取得有效 RED，再做最小实现；复用既有用例与真实入口夹具。只改本票描述的现象，不顺手调整相邻行为。

## Comments

- 2026-11-18：按用户「9 条都开票」新建。未认领、未实施；未推送、未写 GitHub。
