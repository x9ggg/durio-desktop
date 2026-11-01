# 票 20 交互原型：任务控制、改动接受与追踪查询

一次性原型（prototype 技能 LOGIC 分支）。回答的问题：按票 09／10／11／14／22 已裁定的语义，用 durio 设计稿的真实组件把“暂停／停止／审批／恢复”“接受／拒绝／回到检查点”“请求查询／缺失用量／清理清除”放在一起，用户能否一眼看懂状态与后果。

**这不是产品实现，也不是验收证据。** 数字、文件名、模型名都是示意；没有真实模型调用、文件写入或进程。

## 运行

- 双击 `index.html`（需要联网：React 18 与 Geist 字体来自 CDN；设计系统 bundle 已本地复制）。
- 行为测试：`node --test model.test.js`（Node ≥ 20）。
- 发布为 Artifact 时，`index.html` 与同目录的 `durio-*.css/js`、`model.js`、`scenarios.js`、`app.js` 一起上传。

## 文件

| 文件 | 作用 | 来源／去向 |
| --- | --- | --- |
| `model.js` | 纯状态模型：`initial()`／`reduce(state, action)`／`describe(state)`，无 DOM | 值得保留；可作为真实代码库领域模型的起点 |
| `model.test.js` | 行为测试，编码票 09／10／11／14／22 的决议 | 随模型保留 |
| `scenarios.js` | 九个引导场景（起点 + 步骤 + “预期被拒绝”标记） | 随模型保留 |
| `app.js`、`index.html` | 页面外壳：把状态渲染成 `window.Durio` 组件 | 一次性 |
| `durio-bundle.js`、`durio-bundle.css` | 设计系统 artifact `project/components/bundle.*` 的副本（版本 1793383176-28be） | 只读副本 |
| `durio-tokens.css` | 由设计系统 `tokens.json` 生成（脚本见 LOG.md 第 6 条），含三态主题 | 派生文件 |
| `LOG.md` | ub-mode 操作日志 | 记录 |

## 覆盖与未覆盖

覆盖：票面点名的三块（任务控制、改动接受、追踪查询）、首个空目录场景、子智能体整合与副本保留、后台作业与关闭窗口。

未覆盖（留给用户反馈后决定是否补）：编辑器内联 diff 的 hunk 导航与键盘／VoiceOver 流程、Evals 视图、扩展准入界面、记忆视图、持久化对话框（备份／磁盘满／损坏）、代码关系视图。

## 状态

2026-10-31 建立，文件未提交／未推送（`.scratch/` 整体未跟踪）。用户反馈与决议记录在 `../../issues/20-workbench-prototype.md`。
