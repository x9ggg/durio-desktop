# 独立核对的事实（Fable，2026-11-10，只读）

基点 fa714c1b，HEAD 1ee2fa12（merge-base = fa714c1b）。产品候选 048ea270；048ea270..HEAD 非 .scratch 差异为空。
本轮 104 个提交；产品代码 68 文件 +3800/−467（apps/desktop 58 文件）。

| 主张 | 核对结果 |
| --- | --- |
| INT HEAD 1ee2fa12，clean | 一致 |
| 50–75 全部 closed，47／76 open | 一致（票头 State 字段） |
| pnpm check 在 048ea270 上 PASS | Git 内有回执 deliveries/final-048ea270-2026-11-10/01-ordinary-hook/（before/after/exit/stdout） |
| 签名 A、B，Apple Development，Team 4WSZ5T33CY | codesign --verify --deep --strict 两者 OK；Identifier app.durio.desktop.dev；A 运行中 pid 11208 |
| 173 MB 截图进 Git | 目录 76-final-2026-11-09/manual/r5/offline-try1-noaction，约 325 个 0.5 MB PNG；只在本地分支，origin 只有 22298882。「删不掉」是「不改写历史」的规则约束，不是技术约束 |
| 47 的 18 行全部未验证 | 76 票与 76-final README 均如此记录；p1.md 阶段清单本身没有状态列 |

## 疑似缺陷 1（open -a 切 Workspace 后发送区仍显示旧 Task）静态结论

- 前端：RunsPanel 的 `task` state 不随 `workspace` prop 变化重置，App.tsx:338 也没按 workspace id 加 key；`list_runs`（main.rs:514）不按 Workspace 过滤，所以旧 Task 行与旧 Run 卡都留在界面上。
- 宿主：store/turns.rs `task_session` 比较 task.workspace_id 与提交的 workspace_id，不等则 `AcceptError::TaskElsewhere`（「要继续的任务属于另一个 Workspace」）；store/turns/tests.rs:158 有行为级测试。
- 结论：消息不会发到错的 Workspace，宿主会拒收。缺陷是界面陈旧状态＋多余的拒收报错，属 UI 级，修法是切换 Workspace 时清空 `task`（或按 workspace id 重建 RunsPanel）。无需先复现再决定。
