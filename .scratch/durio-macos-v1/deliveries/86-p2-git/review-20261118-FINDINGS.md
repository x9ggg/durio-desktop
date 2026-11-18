# 两轴评审结论与协调者裁定（候选 88559eb7a，基线 02d829fcc）

评审者：两名独立 fresh 子 agent（Claude Opus 5.5，effort medium），并行、互不知结论。范围：产品＋测试代码（排除 .scratch）。

## 需修复（已证实的标准违规／规格违背）——派一名 fresh 实现者

S-H1 「一个决定只放一处」：会移动工作区文件的面板动作定义两份且不一致。宿主 apps/desktop/src-tauri/src/git_panel.rs:212-216 `moving_files`（Switch/Track/Abort）与同文件 :656-659（Switch/Track）；前端 apps/desktop/src/gitPanelView.ts:121-122 `MOVES_FILES` 含 continue。后果：前端与宿主对「继续」判定相反。
  裁定：收敛为宿主单一来源，前端呈现宿主结论。「继续」是否取写入归属/过未保存门控：沿用票 99 A5（规格只要求切换与中止）——除非实现者查到 41/22 Answer 或规格 86 明文要求「继续」也取归属，那就按明文并记自主裁定。
S-H2 「一个决定只放一处」：「仓库仍有未解决冲突」两种来源。git_read/panel.rs:70-80（statuses is_conflicted）与 git_read/conflicts.rs:85（index.conflicts().count()，git_panel.rs:460 使用）。裁定：收敛为一个判定（须保持票 95 的 Repository 全局冲突门控语义）。
S-H3 「一个结论只有一个来源」：视图重算可用性。gitBranchView.ts:29 vs git_read/branches.rs:105-118；gitPanelView.ts:37-46 vs git_panel.rs:582。既有做法：进行中操作由宿主给 continueUnavailable，前端只呈现。后果例：远端分支同名本地分支已存在时行仍可点、点后被拒。裁定：可用性由宿主给出，前端只呈现。
S-H4 「一个决定只放一处」：游离 HEAD 文案 5 种写法：gitBranchView.ts:12、gitEffectView.ts:33、gitOperationLogView.ts:81、restoreGitView.ts:5-6；gitTreeView.ts:18 已有 gitHeadText。裁定：复用一处。若某处显示完整 SHA 是规格明确要求的，保留并说明。
P-1 子目录 Workspace（仓库根在上级）中，暂存/取消暂存/放弃/BranchPicker 切换/中止等面板写操作照常提供，但在 Seatbelt 内必然失败并显示 git 128 原始输出；只有提交会引导「打开仓库根」（96 A1/A4）。规格 US2、§1 支持子目录。裁定：按现有同类做法（96 提交的引导）一致处理——这些写操作在 rootAboveWorkspace 时由宿主判为不可用并给出「打开仓库根」引导，而不是派发后失败。（与 S-H3 同一处收敛。）
P-2 场景 8 证据没有走规格指定接缝 ②（p2 场景 8 ｜①②）：git_panel/tests/branches.rs:428-518、tests/resolution.rs:387-434 直接 fx.writes.acquire + pending_collection 合成 Run。裁定：补一条经接缝 ② 的端到端用例：真实脚本化写入 Run 持有写入归属时，面板切换与中止被拒并给出可见原因；Run 收束后可执行。若首跑即通过，如实记为回归证据（非 RED），不改产品。
P-4 票 41 Q9 表格对三种提交失败都「记录为失败」，但缺作者身份在派发前拒绝且无任何记录（commit_tests.rs:312 断言 records().is_empty()）。裁定：实现者先读 41 Q9 原文核实。若 Q9 明文覆盖缺身份→在保持「派发前拒绝」（86 §3）的同时让操作记录出现一条失败条目（41 优先于 86），并改那条断言为新行为（这是规格驱动的行为变化，不是删除测试）；若 Q9 不覆盖→不改，写自主裁定说明。

## 不修，单列给用户（可选建议／待用户裁定）
- P-3 继续/终端在 Run 期间产生的提交带 durio 标记并标「归属不确定」，与票 100 验收字面「用户在面板或终端做的提交不带标记」相反；按 41 Q8（优先级高于票）由 100 A2 裁定，99 已披露。待用户接受时裁定。
- 范围蔓延（已有裁定）：92 BranchAdvanced 效果；91 同提交不同分支提示；96 A2 宿主拒绝空提交信息。
- Standards 气味（判断）：HEAD 解析两套（git_read/capture.rs:13-41 vs git_read.rs:221-252，upstream.rs/status.rs unborn match）；「找仓库，找不到报不是 Git 仓库」重复约 9 处；current_root/current_registered_root 重复；状态读取失败文案两份（git_panel.rs:379-380/:529-530）；branches.rs:168-171 自建 StatusOptions 未排除 submodule；GitPanelAction 多处 match 与 :430 unreachable!；(root, workspace, nested) Data Clump；"GIT_CONFIG_GLOBAL" 字面量耦合 supervisor.rs:456；GitCapture 两个 Option 与 GitHead 重叠；panel.rs:158 (String,u32) 元组；git_panel.rs:80-89,110-114 cfg(test) 计时 eprintln!。
  注：其中 branches.rs:168-171「对未提交另有一种判定」若与 S-H2 同类，实现者可在收敛 S-H2 时一并处理，但不得扩大到其余气味。
- 已知历史失败：98 合并 hook 首次 dscl eDSInvalidReference；96 when_the_gateway_is_lost… 一次 free_port 竞态；87 历史完整检查缺输出——均未定因。
- 99 偏差 R1：继续/中止 RED 事后由桩源补得。
- 100 A4：pending 收束时归属交叠不延长。

## 复核评审（修复 diff 88559eb7a...e38975556）
结论：S-H1..H4、P-1、P-2、P-4 均已消除原问题；无新阻断缺陷；改动的既有断言属规格驱动。
可选建议（不修）：gitCommitView.ts:68 writesUnavailable/冲突原因顺序与宿主 git_panel.rs:385-387 相反（两边都拒绝，行为无差）；in_progress 局部闭包 `reach` 遮蔽同名函数；restoreGitView.ts:7 `capture.head ?? ''` 内部兜底；gitBranchView.ts:36-37 占用后缀文案与宿主 local_unavailable 两份副本；P-4 界面「Git 操作未启动：…」与 41 Q9「记录为失败」字面差异（待用户确认）；P-2 用例 40×25ms 轮询等待写入归属释放，时限偏紧有偶发风险；协议 movedFiles 注释在被拒/未启动时也为 true（无害）。
