# 89：编辑器里的冲突块

ID: 89
Type: task
Status: ready-for-agent
State: open
Assignee: implement_89_a1
Blocked by: none
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（本地实现与自动证据已保存，待 merger 集成后技术关闭；远端恢复后创建真实映射）
Updated: 2026-11-14

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 打开含 Git 冲突标记的文件时，编辑器高亮每个冲突块，可以在冲突之间跳转，并对每一块一键采用当前、采用传入或两者都保留。

**Blocked by:** None（无前置，可立即开始）。

## Acceptance criteria

- [x] 编辑器识别缓冲中的冲突标记块并高亮其当前侧与传入侧；含 diff3 风格的共同祖先段时同样识别。
- [x] 提供上一处／下一处导航，并显示冲突块数量。
- [x] 每块提供「采用当前」「采用传入」「两者都保留」，结果是去掉标记后的对应内容。
- [x] 三个动作是普通缓冲编辑：可撤销，使缓冲变为未保存，不直接写盘。
- [x] 标记不完整或嵌套异常的片段不被当作冲突块，也不被动作改动。
- [x] 视图层能回答「这段文本是否仍含冲突标记」，供后续「标记为已解决」的警告使用。
- [x] 不依赖仓库状态：任何含标记的文本文件都适用。

## Scope and verification

不做三方合并编辑器；不涉及暂存、继续或中止。

验证沿用[父规格的 Testing Decisions](86-p2-git-operations.md#testing-decisions)：接缝 ③（视图函数），沿用编辑器既有视图测试的做法；场景 11 的块级动作部分。领域依据：[票 41](41-git-operations-surface.md#answer) Q6。 本票通过只证明本切片，不自动宣告 P2「Git 操作面」行通过。

## Delivery record

- 分支：`ticket/89-editor-conflict-blocks`；产品提交：`6b8cec79b213495b6009cf2ccea21351de724c65`，从集成起点 `101da0f850f949f5bc1675b004601ffe99eb067e` 创建。
- 测试失败路径清理：`2a9c3cab22bd92a15aeb0521354e233149135060`；完整本地 `pnpm check` 通过，最终聚焦 30/30，CRAP 最高 7，dryer 无 >=0.8 重复，逐点变异最终 56 KILLED／2 等价存活。详见交付记录中的有效性限制与原始失败保留。
- [逐项验收、RED／GREEN、度量与限制](../deliveries/86-p2-git/89/README.md)；[行动与自主裁定记录](../deliveries/86-p2-git/89/ACTIONS.md)。原始输出在 `/Users/nineofour/Durio-artifacts/p2-git-86/89/`，不依赖 worktree 的 ignored 文件。
- 本票保留 open，等待 merger 并入集成分支并保存受影响检查；未改共享 README／SYNC。checkbox 只表示本票自动验收切片有证据，不代表原生验收或整个 P2 Git 行通过。

## Comments

- 2026-11-14，自主裁定：导航从光标循环到上一／下一完整块；「两者都保留」按当前后传入拼接，diff3 祖先不进入结果。识别行首完整的标准七字符或更长且长度一致标记；不读取仓库配置猜测短标记。嵌套区域整体不操作，`conflictView(text).hasMarkers` 独立回答残留标记，供后续警告复用。
- 2026-11-14：完成本票实现与四轮有效 RED→GREEN。纯视图与既有 Monaco 接线夹具证明缓冲结果、未保存、撤销、无直接保存及只读／在途写入／退出冻结／陈旧动作保护。遵守本轮 SESSION，不做原生 UI、真实模型、Keychain／签名／TCC 操作，不推送、不写 GitHub、不合 main。
