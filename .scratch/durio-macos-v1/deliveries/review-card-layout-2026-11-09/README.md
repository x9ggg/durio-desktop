# 改动审阅文件卡：状态文字被挤成一字一行（2026-11-09）

结论：文件卡标题行是一个可换行的 flex 行，状态文字用了 `flex-1`，也就是 `flex: 1 1 0%`。WebKit 断行时，这个元素的假设宽度是 0，最小宽度是一个汉字，所以它总能留在第一行；三个按钮的宽度排完以后，它只剩约 15px。现在状态文字回到按内容计算宽度，三个按钮放进同一个靠右的组里。行宽不够时，按钮组整体换到下一行，状态文字保持成句。

- 现象来源：签名 A 候选 9c8d8c95，62 标签原生证据 `deliveries/62-labels-2026-11-09/shots/05、06`。`config.txt` 带「归属不确定」和「不在 Agent 写入范围」两个标签，状态为「待审阅 · 请重新确认当前磁盘版本」。
- 修复位置：`apps/desktop/src/ReviewPanel.tsx`。第一版只改了 `FileRowView`；评审跟进后，`BatchCardView` 的批次头也按同一方式修复，见文末「评审跟进」。Diff 区和 `reviewView.ts` 没有改动。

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
| 批次头最长状态「写入者仍持有写入归属…」 | 320px／1 行 | 1100px 下不变；窄宽见「评审跟进」 |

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
- 变异（第一轮，非正式）：[mutation/summary](../../../checks/review-card-layout-mutation/summary.txt) 里只有手工 diff 和 TAP 输出，没有 `phase: "mutant"` 收据，也没有经过 `check:evidence compare`，所以其中的 KILLED／SURVIVED 只能当非正式观察，不是结论。按 testing.md 走完流程的结论见下文「评审跟进」。

## 评审跟进（review-dd38875a）

评审指出两处问题。这两处都已修复，修复位置仍只在 `ReviewPanel.tsx`。

1. 400px 视口（卡宽 270px）下按钮文字被拆开，例如「查看／Diff」「接受此文／件」。原因是 dd38875a 加的按钮组不换行，于是整组收缩，按钮跟着收缩。修复：按钮组加 `flex-wrap`，按钮放不下时逐个整体换行。
2. 批次头和文件卡原先是同一种缺陷：状态用 `flex-1`，所在行不换行。460px 时最长状态只有 24px 宽、折成 14 行，「7 项改动 · 6 项待审阅」为 13px、10 行。修复方式与文件卡相同：行改为 `flex-wrap`，状态按内容取宽，两个按钮放进 `ml-auto flex flex-wrap` 组。修复后 460px 时，批次头状态为 310px／1 行和 117px／1 行；400px 时为 270px／2 行和 117px／1 行。修复前 400px 共有 25 个按钮标签被拆开，修复后为 0。

第一版说明中「560px 下批次头不会一字一行」只在 560px 成立，460px 以下并不成立，这句已作废。现在 1100、560、460、400 四个宽度下，状态文字都不会一字一行，按钮文字也都不会被拆开。

- 夹具增加 560、460、400 三个宽度，每个宽度测三项：文件状态、批次头状态、按钮标签行数。plan 的 environment 写明了 `PLAYWRIGHT_CORE` 和 `WEBKIT_EXECUTABLE=/Users/nineofour/Library/Caches/ms-playwright/webkit-2359/pw_run.sh`。playwright-core 1.64 默认查找 webkit-2368，本机没有。
- RED [review-card-layout-red-4](../../../checks/review-card-layout-red-4/)（dd38875a 代码）：`at 460px the batch header status keeps a phrase column`、`at 460px every action button label stays on one line`、`at 400px the batch header status keeps a phrase column`、`at 400px every action button label stays on one line` 失败，其余 14 项通过。截图和测量文件以 `before-*` 命名。
- GREEN [review-card-layout-green-5](../../../checks/review-card-layout-green-5/)：18/18 PASS，截图和测量文件以 `after-*` 命名。

### 变异（收据＋compare）

目录是 [review-card-layout-mutants](../../../checks/review-card-layout-mutants/)。先在提交后的 HEAD 上记录 `baseline`，结果 PASS。每个变异只改 `ReviewPanel.tsx` 的一处，用同一份 plan 跑 `phase: "mutant"`，再用 `pnpm check:evidence compare` 核对。下表结论都来自 `compare-report*.json`：

| 变异 | compare | killedBy |
| --- | --- | --- |
| M1 文件状态改回 `flex-1` | KILLED | config.txt 两行；460px 文件状态 |
| M2 文件状态 `flex-auto` | SURVIVED | 等价：grow 占掉自由空间，按钮组仍然贴右 |
| M3 文件按钮组去掉 `ml-auto` | KILLED | 三个动作同一行、靠右 |
| M4 文件按钮组去掉 `flex` | KILLED | 同上（间距） |
| M5 文件行去掉 `flex-wrap` | KILLED | gone.txt 两行；560、460、400px 文件状态 |
| M6 文件按钮组加 `min-w-0` | SURVIVED | 只在卡宽小于三个按钮的 min-content 时才有差别，可达宽度内等价 |
| M7 文件按钮组去掉 `flex-wrap` | KILLED | 400px 按钮标签 |
| H1 批次头状态改回 `flex-1` | KILLED | 460px 批次头状态 |
| H2 批次头行去掉 `flex-wrap` | 先 INVALID，后 KILLED | 预先声明的签名是 header/took，实际失败的是按钮标签用例，所以先判 INVALID（`compare-report.json`，保留）。按实际失败目标改签名为「broke over」后重比，得到 KILLED（`compare-report-2.json`），killedBy 是 460px 和 400px 的按钮标签 |
| H3 批次头按钮组去掉 `flex-wrap` | SURVIVED | 只有两个按钮；行可换行时，整组在 270px 内放得下，可达宽度内等价 |

## 观察（未改）

- 重命名卡的「重命名（自 …/OldName.tsx）」没有 `break-all`，窄宽下会横向溢出卡片。修复前后都一样，不在本票范围。
- 版本事实行（`Facts`）在 400px 时会把「字节」拆成「字／节」，修复前后都一样，不在本票范围。
- 按钮组换行后，在本行内左对齐（这一行里没有 `ml-auto` 可以推开的空间）。
