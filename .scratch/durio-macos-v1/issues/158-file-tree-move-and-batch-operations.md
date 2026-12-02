# 158：文件树同根拖放移动与多选批量操作

ID: 158
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-12-02 用户接受）
Assignee: none
Blocked by: none
Parent: 154
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-02 用户接受、本地 closed／completed 并快进合入 main；远端恢复并获授权后创建真实映射并回读）
Implementation baseline: 4e0fe0e10
Updated: 2026-12-02（用户接受并快进合入 main）

父规格：[154：工作台 P2 收尾](154-workbench-p2-closing.md)（Track D2 · Wave 1，与 [155](155-global-instructions-and-instruction-management.md) 并行；**不改动核心库 Schema**，复用现有 `file_operation` JSON 两段式日志表）。依据：[票 22 Answer](22-project-workbench.md#answer)（Q11／Q12）、[票 09 Answer](09-file-git-recovery.md#answer) 与 [CODING_STANDARDS.md](../../../CODING_STANDARDS.md)。

## What to build

让用户可以在文件树中通过拖放或无鼠标「移动到…」目录选择框在同一工作目录内移动文件与文件夹，并通过 `⌘+点击`、`⇧+点击` 或键盘等价方式多选执行批量移动（同一工作目录内）与批量移到废纸篓（单次确认、不提供永久删除）；所有操作按路径分量在同工作目录内折叠冗余子项、集中确认 busy 后代与关联未保存脏标签、逐项临发布复核对象身份并严守防循环／禁覆盖／跨根拒绝／symlink 与嵌套边界，将移动的源与目标双路径接入混合来源归因，且仅对成功项同步已打开标签与草稿键。

## Blocked by

None (can start immediately)

## Scope & Implementation Contracts

- **宿主 `Move` 与批量操作契约（无 Schema 变更）**：
  - 在 `FileOperation` 协议中新增 `Move { path, object, target_dir }`：显式校验来源与目标目录同属一个已登记 Workspace 且位于其根内、不在 `ProtectedDirs` 禁区；移动源 symlink 时仅移动链接本身（不跟随目标）；目标目录路径上的 symlink 不得逃出 Workspace 根；拒绝把目录移入自身或子孙目录（循环检测）；拒绝移动已登记的子 Workspace 根目录本身；拒绝移动到原父目录（空操作提示）；采用排他改名拒绝覆盖已存在目标；沿用 `file_operation` 表两段式意图–结果日志。
  - 新增批量移动与批量移到废纸篓宿主命令：请求显式携带来源与目标 `workspace_id`（宿主同样拒绝跨 Workspace 移动）；先按**路径分量**且**限定同一 Workspace** 折叠已被选中父目录涵盖的冗余子项（若选中父目录操作失败，被折叠的子项绝不记为成功）；逐项在临发布前重新核对源 `object_id` 与目标目录身份，经 `begin_publication_for` 执行并逐项返回成功项（含移动的新旧路径映射与移入废纸篓的路径列表）及跳过／失败原因。
  - **混合来源双边归因**：更新 `BatchWriters` 对 `file_operation` 的解析，将 `Move` 的**源路径与目标路径**（含结果未知的悬停意图）全部计入用户写入集合，保证与活跃 Run 并发时准确标「混合来源」且绝不进入 Agent `Change Batch`。
- **前端多选、拖放、无鼠标移动与集中确认**：
  - 文件树支持 `⌘+点击` 切换选中、`⇧+点击` 连续多选、焦点追踪与键盘等价操作，支持同 Workspace 内拖放移动（跨 Workspace 释放立即拒绝并提示「不支持跨工作目录移动」），同时提供右键菜单与键盘可触发的「移动到…」目标目录选择对话框（无需鼠标即可移动）。
  - 区分嵌套仓库标记、已登记子 Workspace 与普通子目录边界，不凭「同一树根」断言属于同一 Git 仓库。
  - 单次拖放、批量移动与批量删除在执行前统一递归汇总涉及的 busy 后代文件与关联未保存脏标签：批量删除弹出单一确认框（列项数与路径摘要，写明移到废纸篓可在访达恢复、不永久删除）；涉及 busy 文件时先做一次集中提示（等待／仍执行），二次提交**仅对已确认集合放行**。
  - 部分成功时仅同步成功项：移动项复用编辑器路径迁移（更新标签路径与缓冲草稿键并刷新源／目标两端目录），删除项保留已打开标签内容并标「已删除」，失败或跳过项维持原状并逐项展示原因。

## Acceptance Criteria

- [x] 同一 Workspace 内通过拖放或「移动到…」对话框移动文件与目录成功，已打开标签与草稿键自动跟随更新，源与目标两端目录树刷新；跨 Workspace 拖放或请求被前后端双重拒绝并提示「不支持跨工作目录移动」。
- [x] 把目录移入自身或子孙目录、目标已存在、移动到原父目录、移动已登记子 Workspace 根目录、目标目录经 symlink 逃出 Workspace 根时均被拒绝；移动源 symlink 时仅移动链接本身。
- [x] 多选（`⌘`/`⇧` 与键盘等价）批量移到废纸篓与批量移动按路径分量在同 Workspace 内折叠冗余子项；选中父目录失败时被涵盖子项绝不记为成功；批量删除使用单一确认框移入废纸篓且保留打开标签内容标「已删除」。
- [x] 单拖、批移、批删涉及 busy 后代或关联脏标签时触发集中确认，且二次提交仅放行已确认集合；逐项临发布前若源 `object_id` 或目标目录身份变化则该项失败跳过，部分成功时仅同步成功项并逐项汇报原因。
- [x] `Move`（含结果未知意图）的源路径与目标路径均计入 `BatchWriters` 用户写入集合（与活跃 Run 并发改同路径时标「混合来源」），且全部用户文件操作不进入 Agent `Change Batch`。
- [x] 完整 `pnpm check` exit 0，含接缝 ① 与接缝 ③ 新增自动化测试。

## Comments

- 2026-12-01：从[父规格 154](154-workbench-p2-closing.md)（经 Codex 只读评审修订）拆出（Track D2 · Wave 1，无 Schema 变更，与 [155](155-global-instructions-and-instruction-management.md) 并行），`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施。未修改产品代码、未推送、未写 GitHub。
- 2026-12-02，实现与核验（分支 `ticket/158-file-tree-move-and-batch` @ `c219e9797` [主实现 `5a6bf27fc` ＋ 修复 `c219e9797`]，Wave 1，合并提交 `625b9139d`，无 Schema 变更，待用户接受）：完成 `FileOperation::Move` 与 `batch_move_files`/`batch_delete_files` 宿主命令（同 Workspace 边界、防循环、禁覆盖、子 Workspace 根保护、symlink 链接自身移动与目标路径越界拦截、按路径分量同根折叠、临发布 `object_id`／目标目录身份复核及 `file_operation` 两段式日志），将 `Move` 源与目标双路径（含结果未知意图）纳入 `BatchWriters`；前端实现多选（`⌘`/`⇧` 与键盘等价）、同根拖放与「移动到…」无鼠标目录选择对话框、递归 busy／脏标签集中确认及部分成功标签与草稿键同步。双路独立核验通过（`verifier-ts` #25、`verifier-rust` #26），并在 `8bdf40c9d` 补齐 Seam B 跨票回归测试（`seam_b_move_and_replace_undo_combined_provenance_and_move_then_undo_holds`），通过双轴 `code-review` 终审（`review-154-std` #141、`review-154-spec` #142）与完整 `pnpm check` exit 0（**2,674 通过**／0 失败／26 ignored／0 警告）。保持 `State: open（已实现于 int/p2-workbench-closing-154，待用户接受）`；未推送、未写 GitHub。
- 2026-12-02，用户接受并本地合入 `main`：用户显式确认按选项 1 接受规格 `154`（子票 `155`–`160`），最终产品提交 `eaf5cacc3` 通过完整 `pnpm check` exit 0（**2,680 通过** [desktop TS 846、Gateway TS 65、fixtures 155、Rust workspace 1,614]／0 失败／26 ignored／0 警告）、双轴 `code-review` 与原生修复复审均 0 findings，两轮 cmux 原生界面验收组合 S0–S4 **13/13 场景通过**（详见[原生界面验收报告](../deliveries/154-workbench-p2-closing/native-20261202/README.md)）。`main` 从 `9c8a8d0b4` 以 `git merge --ff-only` 快进至 `int/p2-workbench-closing-154`，本票本地置为 `closed`／`completed`；未推送、未写 GitHub。
