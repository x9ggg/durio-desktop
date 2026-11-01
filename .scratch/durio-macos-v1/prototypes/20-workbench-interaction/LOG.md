# 操作日志（ub-mode · 票 20 交互原型）

按 ub-mode「Keep a Log」记录每一步动作与原因。时间均为 2026-10-31。

1. 读取 `docs/agents/issue-tracker.md`、地图、票 20 全文——确定 wayfinder 模式为 work-through，票类型 prototype（HITL）。
2. 认领票 20（Status: claimed，Assignee: nineofour），更新 README 进度——wayfinder 要求工作前先认领。
3. 读取前置票 09／10／11／14／22 的 Answer 与设计偏离——原型必须按已裁定语义建模，不另造行为。
4. 读取设计系统 README／tokens／index.d.ts／关键页面预览——原型复用 `window.Durio` 真实组件而非另起视觉系统（票面要求）。
5. 选择 prototype 技能 LOGIC 分支——问题是“状态模型与交互能否被理解”，不是“长什么样”。
6. 生成 `durio-tokens.css`（脚本 `gen_tokens.py`，从 tokens.json 派生）——Build the Lever：三态主题（系统／Custard／Husk）由脚本保证一致。
7. 复制 bundle.js／bundle.css 并检查 `</script`、`<!--`、`data-theme`——按 format.md 的内联检查要求；结果均为 0。
8. 先写 `model.test.js` 并运行看失败，再实现 `model.js`——TDD：测试先于代码，测试编码的是票 09／10／11／14 的决议。
9. 首轮测试 17 过 3 败：动作对象的 `id`（动作名）与参数 `id`（子智能体／检查点）同名互相覆盖——Attack the Premise：一个字段两种含义。改为 `subId`／`checkpointId`，子智能体补记 `runId`，重跑测试。
10. 写 `app.js`（视图：把状态渲染成 `window.Durio` 组件，左侧外壳含引导场景／自由操作／日志／状态）与 `index.html`——页面是一次性的薄壳，不含规则（Boundary Discipline）。
11. 本机 `http.server` 托管后在 Chrome 跑通九个场景、全部自由操作与三个视图：0 异常、0 控制台错误——一次可视化检查，只修一处（右侧栏路径截断改为换行）。
12. 发布为 Artifact 并关闭本地服务与标签页；原型文件保留在仓库 `.scratch/` 下（未提交／未推送）。
13. 登记票 20 Comments（指针＋八个待答问题）、SYNC.md 记录与待办行、README 进度——决议只在用户反馈后写入 Answer，本票保持 claimed。
14. 用户回复“都可以”：票 20 本地解决（Answer 写入交互定稿与状态模型输入），地图 Decisions so far 追加索引；未覆盖项拆为票 28（第二轮原型，blocked-by 20），README／SYNC 同步更新。
