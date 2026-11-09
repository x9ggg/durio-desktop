# 改动审阅文件卡：状态文字被挤成一字一行（2026-11-09）

结论：文件卡标题行是一个可换行的 flex 行，状态文字用了 `flex-1`，也就是 `flex: 1 1 0%`。WebKit 断行时，这个元素的假设宽度是 0，最小宽度是一个汉字，所以它总能留在第一行；三个按钮的宽度排完以后，它只剩约 15px。现在状态文字回到按内容计算宽度，三个按钮放进同一个靠右的组里。行宽不够时，按钮组整体换到下一行，状态文字保持成句。

- 现象来源：签名 A 候选 9c8d8c95，62 标签原生证据 `deliveries/62-labels-2026-11-09/shots/05、06`。`config.txt` 带「归属不确定」和「不在 Agent 写入范围」两个标签，状态为「待审阅 · 请重新确认当前磁盘版本」。
- 修复位置：`apps/desktop/src/ReviewPanel.tsx::FileRowView`，只改这一处。批次头、Diff 区和 `reviewView.ts` 都没有改动。

## 复现与测量（WebKit）

夹具在 [harness](../../../checks/review-card-layout-harness/)。`entry.tsx` 渲染真实的 `ReviewPanel`，外层容器与 App 相同（`max-w-3xl p-8`），Tauri `invoke` 返回合成批次。`layout.test.mjs` 先用应用自己的 `vite.config.ts` 和 `styles.css` 构建，再在 Playwright WebKit 中按 1100×760 视口（应用默认窗口）测量，卡片宽 638px。WebKit 与 WKWebView 是同一引擎。夹具依赖仓库外的 playwright-core，因此不进入 `pnpm test`；`node --test` 跑不了渲染，仓库内也没有能如实断言布局的测试接缝。

| 卡片 | 修复前 状态宽／行数／卡高 | 修复后 |
| --- | --- | --- |
| config.txt（两标签＋过时接受） | 15px／15 行／308px | 179px／1 行／118px |
| mixed.txt（四标签＋过时接受） | 28px／8 行／230px | 179px／1 行／118px |
| hello.txt（一标签＋过时接受） | 149px／2 行／100px | 179px／1 行／118px |
| 长路径重命名＋两标签＋过时接受 | 330px／1 行／142px | 179px／1 行／142px |
| 结果未确认＋两标签 | 37px／1 行／118px | 36px／1 行／118px |
| 已接受＋两标签 | 177px／1 行／128px | 132px／1 行／118px |
| 批次头最长状态「写入者仍持有写入归属…」 | 320px／1 行 | 不变 |

截图：[修复前](../../../checks/review-card-layout-red-3/webkit-before.png)、[修复后](../../../checks/review-card-layout-green-4/webkit-after.png)。

## RED → GREEN

所有证据都用 `pnpm check:evidence run` 记录，旧目录保留不动。

- [review-card-layout-red](../../../checks/review-card-layout-red/)：第一次有效 RED。高度测试当时叫 six lines，上限 136px。
- [review-card-layout-red-2](../../../checks/review-card-layout-red-2/)：长路径卡在修复前后都是 142px，所以上限改为七行（152px），在修复前代码上重新取 RED。
- [review-card-layout-green](../../../checks/review-card-layout-green/)：第一版修复只把状态改成 `flex-auto`，测试通过；但截图显示三个按钮被拆到两行，这一版没有采用。
- [review-card-layout-red-3](../../../checks/review-card-layout-red-3/)：夹具加入批次头测量，并改为跳过按钮组 span 定位状态文字后，在修复前代码上重新取 RED。失败的 4 项：config.txt、mixed.txt、phrase-wide、seven lines。
- [green-2](../../../checks/review-card-layout-green-2/)、[green-3](../../../checks/review-card-layout-green-3/)、[green-4](../../../checks/review-card-layout-green-4/)：最终修复。green-3 加了「三个动作同一行、靠右」，green-4 又加了按钮间距断言。最终 9/9 PASS。

## 质量

- CRAP（`--no-coverage`，[crapper.txt](../../../checks/review-card-layout-quality/crapper.txt)）：`FileRowView` 的 CC 为 1。TSX 不在任何测试里加载，覆盖率按 0 计算，CRAP 为 2。
- dryer（0.8，`apps/desktop/src`，[dryer.txt](../../../checks/review-card-layout-quality/dryer.txt)）：`ReviewPanel.tsx` 没有候选。
- 变异：mutator 看不到 JSX 类名，所以手工施加，并用 WebKit 夹具判定，见 [summary](../../../checks/review-card-layout-mutation/summary.txt)。状态 `flex-1`、去掉 `ml-auto`、行改为 nowrap 都被 KILLED；按钮组不再是 flex 的变异，补上间距断言后也被 KILLED。状态改 `flex-auto`、按钮组加 `min-w-0` 两个变异 SURVIVED，在测量宽度下它们与修复等价。

## 观察（未改）

- 视口缩到 560px（卡宽 430px）时，状态仍是 1 行。批次头仍用 `flex-1` 且不换行，最长状态会折成 3 行、112px 宽，但不会一字一行；长路径卡的高度为 198px。默认窗口是 1100px，不在本票范围。
