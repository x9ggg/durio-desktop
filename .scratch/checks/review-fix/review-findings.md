# 集成分支 46a52d921 评审发现（待修）

## 必修（缺陷）
S1 [104] gitPanelView.ts:190 只在 s.toolchain === false 时标 untilToolchain；GitPanelControls.tsx:49 吞掉 toolchain_status 读取失败，状态停在 undefined → 首读未返回/失败时的工具链拒绝在登记后仍显示。未知应按「不可执行」处理。
S2 [106] git_read.rs:177-188 改写原因只看类别 Index + 文本 "no longer exists" + 文件存在，未核对长度 → 正常长度 index 遇此报错会显示「只有 10240 字节，短于最小长度」。改为以实际长度判定（短于 Git index 最小长度才改写），并尽量去掉对 libgit2 报错文本的依赖（Standards 4）。
S3 [107] GitCommitBox.tsx 用点击时捕获的 message 回写；working 在 refresh 前复位，输入框可编辑 → 提交失败且用户期间改了信息，改动被旧值覆盖。失败/未启动时不应回写旧值（保留当前输入）；成功时清空。
S4 [104/105] 两个窗口 focus 监听：GitPanelControls.tsx:44-58（重读 toolchain_status）与 gitTreeView.ts:122 followWindowFocus（FilesPanel.tsx:130）。合并为一处决定（CODING_STANDARDS「一个决定只放一处」）。

## 标准判断题（修）
T1 gitCommitView.ts:71-73 messageAfterCommit 自判「提交成功」(code===0)，gitPanelView.ts:347-353 finishedText 已判结局，且对 collection pending 处理不一致 → 共用一个判定。
T2 gitPanelView.ts:189-190 refusedWithoutToolchain 在前端推断拒绝原因是工具链，宿主 git_panel.rs:369 的未启动原因没带分类。若宿主记录/错误已有或可低成本带出结构化分类（如环境前提种类），改为以宿主分类为准；若需大改协议，保留现状并在交回中说明理由。
T3 git_panel.rs:86-91,369-401 Option<Supervisor> / Result<(),String> / Result<Prepared,String> 表达同一「环境前提」，靠 :401 unreachable! 兜底 → 合成一个枚举，让非法状态不可表达；同时把 dispatch CRAP（19）降到 10 以下。
T4 gitPanelView.ts::publishPanel CRAP 11.1 → 降到 10 以下。
T5 gitChangesView.ts:158 afterDraft 名字含混；PREFILLED(:155) 属于 ReviewPanel 的提示，放错模块 → 改名/移到所属处。
T6 restoreView.ts:161 requested? 可选但唯一生产调用方 ReviewPanel.tsx:124 必传 → 改为必填。

## 不修（记录）
- restore.rs 用裸 bool 表示 replaced（:556,763,496）——判断题，协议字段已定，暂不动。
- supervisor.rs:475 account_git_config 仅转发——它是 supervisor 接缝，保留。
