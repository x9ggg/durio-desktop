# 编码标准

评审时读取。这里只收需要判断的规则；工具能判定的规则做成检查，入口见 `docs/agents/testing.md`。

## 一个结论只有一个来源

界面展示的结论取自产生它的那一处判定，视图只负责呈现。

例：验证计划行与 VerifyReport 都取同一份 `ItemJudgment`（`apps/desktop/src/verificationView.ts` 的 `judgmentRow`）。计划行曾按证据自身的结论上色，与报告不一致。

## 一个决定只放一处

同一个阈值、窗口或判定条件只定义一次，其他位置引用它。

例：用户写入窗口是 `apps/desktop/src-tauri/src/store/review.rs` 的常量 `USER_WRITE_WINDOW`，两处查询共用。

## 在边界解析，失败即拒绝

外部输入在进入处解析一次。无法识别的值带着上下文报错并拒绝，内部代码信任解析后的类型。

## 结果如实列出被跳过的对象

操作跳过、降级或只完成一部分时，结果逐项列出这些对象及原因。

例：整批 Restore 把范围外的改动列为 `OutsideAgentReach`，整体结局不报「已恢复」。
