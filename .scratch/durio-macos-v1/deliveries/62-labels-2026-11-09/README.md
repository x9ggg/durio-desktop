# 62：真实 Pi Run 下的两种来源标签（原生，2026-11-09）

结论：两种标签都在签名 Tier A 应用里原生观察到了。「归属不确定」和「不在 Agent 写入范围」同时出现在 `config.txt` 上；之后两项旧接受因外部改动过时，`hello.txt` 也通过另一条路径显示「归属不确定」。核心库只读副本里的记录能解释每个文件为什么得到这些标签。

- 应用：pid 3298，`~/Durio-artifacts/2026-11-09/final-9c8d8c95/signed/a/durio.app`（Apple Development，CDHash `5dfe72ac…`，候选 9c8d8c95，数据区 `app.durio.desktop.dev` v40）。详见 [app-identity.txt](app-identity.txt)。没有向任何进程发信号。
- Workspace：新建 `~/Durio-artifacts/2026-11-09/62-ws/`，种子文件只有 `README.md` 和 `config.txt`。用产品的打开请求 `open -a <app> <dir>` 打开，界面显示「已打开并新登记」。
- 模型：OpenDesign · deepseek-v4.1-flash，凭证是钥匙串引用 opendesign-p1，凭证值没有读取，也没有输入。**2 个 ModelRequest，2 个 Attempt**，都是 completed 200。
- UI 用 cmux-cua 操作，截图用 `screencapture -x -o -l 1357`。数据库只查询 core.db、-wal、-shm 的拷贝，见 [db/readback.txt](db/readback.txt)。

## 代码依据（INT 28b17475）

- `store/review.rs::agent_targets/exact_targets`：如果该 Run 在批次窗口内交出的调用全部是带登记目标的 Pi 文件工具步，并且窗口内没有 Agent 启动的进程实例，Agent 的写入范围就只包含这些目标（目标来自 `file_tools.rs::recorded_target`，记为实际位置）。只要有 shell 调用、无步骤调用或开发服务器，范围就按整个根目录计算，这时不会出现「不在 Agent 写入范围」。
- `store/review.rs::USER_WRITE_WINDOW`（`requested_at <= until AND coalesce(ended_at, requested_at) >= opened`）：只把与窗口重叠的 `file_save`、`file_operation` 算作用户写入。
- `review.rs::Writers::origin`：改动路径不在范围内时得到 `Origin::Outside { yours }`，其中 `yours` 表示是否有已记下结果的用户写入。`sources()` 对 `Outside{yours:false}` 同时给出 `AttributionUncertain` 和 `OutsideAgentReach`。
- `review.rs::after_result`：批次结果之后磁盘版本又变了，并且最近一次有记录的写入（保存或恢复）不能解释这个变化，此时得到 `AttributionUncertain`；接受记录的版本和身份与磁盘不再一致时，回到待审阅。

## 场景与时间线（毫秒时间戳来自核心库副本和 [timeline-external-writes.log](timeline-external-writes.log)）

| 时刻 | 事件 |
| --- | --- |
| 22:22:54 | `open -a` 打开 62-ws，点「新任务」（[01](shots/01-workspace-opened-new-task.png)）。在产品外启动 [watch.sh](watch.sh)：发现 `hello.txt` 后立即在产品外向 `config.txt` 追加一行 |
| 1794234258694 | Run `01a1c0b2-1505…` 受理，提示词要求只用 write 工具创建 hello.txt 和 bye.txt（[02](shots/02-prompt-typed.png)） |
| …264544／264547 | 两个 write ToolCall，每个只有一步，`op=write`，target 分别是 62-ws/bye.txt 和 62-ws/hello.txt |
| 1794234264657 | Change Batch `01a1c0b2-2c51…` 打开，基线中只有 README.md 和 config.txt（18 B） |
| 1794234264944 | **在产品外追加 config.txt**，这一刻在批次窗口内 |
| 1794234266897 | Run completed |
| 1794234266964 | 批次结果捕获，config.txt 为 54 B（`5fc1052c16b7`），新增 hello.txt 和 bye.txt |
| 截图 | 改动审阅：**config.txt 修改 ·「归属不确定」·「不在 Agent 写入范围」**，「拒绝此文件（恢复）」为禁用状态。bye.txt 和 hello.txt 没有来源标签（[03](shots/03-review-config-two-labels.png)） |
| 1794234400418／401748 | 逐文件接受 hello.txt 和 config.txt，`change_acceptance` 记下 sha 与对象身份（[04](shots/04-accepted-hello-and-config.png)） |
| 1794234422259／422299 | 在产品外覆盖 hello.txt（22 B，`cd60e3cbc263`），再向 config.txt 追加（62 B，`49be9fa9eec6`） |
| 截图 | 界面自动刷新为 3 项待审阅：config.txt 仍有两种标签，状态为「待审阅 · 请重新确认当前磁盘版本」；**hello.txt 新增「归属不确定」**，状态同样是待审阅·请重新确认（[05](shots/05-after-external-edits.png)、[06](shots/06-after-external-edits-hello.png)） |

## 每个文件为什么得到这些标签（对应 [db/readback.txt](db/readback.txt)）

- **config.txt：「归属不确定」+「不在 Agent 写入范围」**。窗口 [264657, 266964] 内，Agent 范围就是两个登记目标 hello.txt 和 bye.txt：两个调用都只有 write 步，并且没有 Agent 进程实例（`agent_servers_in_window = 0`）。config.txt 的基线到结果发生了变化，但它不在范围内，所以是 `Outside`。窗口内 `file_save` 和 `file_operation` 都是 0，因此 `yours=false`，两种标签同时给出。
- **hello.txt：「归属不确定」（结果之后）**。结果版本是 `5891b5b522d5`，磁盘现在是 `cd60e3cbc263`。这个路径上没有保存记录（`user_saves_after_result_on_paths = 0`），也没有恢复记录（`restore_items_touching_62-ws = 0`），所以 `after_result` 判为归属不确定。它本身在 Agent 范围内，没有 `OutsideAgentReach`。
- **过时接受**：两条 `change_acceptance` 仍然保留，作为历史。磁盘版本和接受版本不一致，所以界面显示这两个文件待审阅，需要重新确认。
- **bye.txt**：在范围内，窗口内没有用户写入，结果之后也没有变化，所以没有标签。

## 与 62 验收的对照（只覆盖本次原生补证范围）

1. 按批次展示改动、Diff 比较基线与磁盘：本次显示了新建和修改两类，以及基线、批次结果和磁盘现在三个版本。删除和重命名沿用既有证据，本次没有重做。
2. 接受前重验版本：本次逐文件接受后，卡片显示「已接受 · sha」。过时视图被拒绝的情况本次没有原生演示，沿用既有证据。
3. 外部改动使旧接受失效；混合来源显示归属不确定：**满足**（05、06 和 readback）。「含你的修改」和恢复已在 76-final 和 normal-1 中有证据。
4. 接受与 Run 结束、Verification、写入分开表达：界面文案和 Verification 区独立显示，本次只是顺带观察到，不作为新证据。
5. 受限执行产生改动并演示批次混合来源导致的过时接受：**满足**。config.txt 是范围外的混合来源，接受后又被外部改动，接受随之过时。这次改动由 Pi 文件工具产生，没有经过 Seatbelt shell。原因是 shell 调用会让写入范围按整个根目录计算，范围外标签在机制上就不会出现。受限 shell 产生改动的部分沿用既有证据。

## 观察到的产品现象

- config.txt 卡片在「请重新确认当前磁盘版本」状态下，状态文字被挤成一字一行的窄列，卡片明显变高（05、06）。这只是布局问题，不影响判定。hello.txt 同样的文字可以正常换行，差别在于 config.txt 多一个标签，占用了宽度。
- 模型把两个 write 合在同一次响应里并行调用，所以总共只有 2 个 ModelRequest。
