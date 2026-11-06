# 与 73 的整合接缝

本修复从集成 `1b1cbe7e` 开始，不复制或改写 73 尚未提交的 quit／draft 队列。原 Workspace owner 修复保持。73 合入本修复后应在其最终源上核对以下接口与顺序。

- `Tab.generation` 是同一个 `followEditor` 控制器内不重复的模型生命周期身份。每次新开、重载、草稿恢复、二进制转文本、改名和另存都由 `newGeneration` 分配；关标签和切 Workspace 不重置。不能恢复逐标签 `generation + 1` 或新标签固定 1。
- `Editor.edited(key, generation, mark)` 与 `loaded` 都使用创建模型时捕获的 generation。迟到模型事件必须保留原身份，不能读取当前同路径标签的 generation 重新标记。
- `Snapshot` 现在必含 generation；`MonacoBinding.snapshot` 从模型登记项取得它。73 的 `draftTask`／队列应捕获并保留原 snapshot 与原 owner；不能在队列执行时用当前标签身份包装旧文本。没有模型时 generation 为 -1，控制器拒绝写入，不得把空 snapshot 当成当前缓冲。
- 控制器在 save／persist／saveAs／recreate／close-discard／改名带走缓冲之前使用同一模型身份接缝。保存后的 drop 与 check 等待也携带具体 Tab；核对确实采用的静默重载可以延续本次保存成功，同路径另一次打开不可以。公开 `Editor.save`／`reload` 仍返回 boolean。
- 当前 Binding 在模型 release 时取消该 key 的旧去抖定时器，并在回调中核对捕获的 generation。73 需与自己的 draft 队列／flush 屏障合并，保留旧 callback 不能取消或替代新模型草稿的条件；本修复不提供串行 put/drop 持久化队列。
- 选区现在携带模型 generation；`selectionFrom` 只读取范围，Binding 加上身份，`selectionAttachment` 与当前标签核对。不能把旧显示模型的文本绑定到新文件版本。

整合后保留 `bufferView.test.ts` 的合并状态 close/reopen、restore、rename-destination 和保存等待窗口；保留真实 `MonacoBinding` 的旧 callback／snapshot／selection／timer 测试，并按 73 改变的队列与退出屏障补受影响验证。合并冲突不能删除这些条件以取得绿色。

本轮接线测试执行实际 Binding、控制器和 modelPlan；只在 Node loader 边界替换浏览器 Monaco 依赖，并用本地 TypeScript 做参数属性的语法降低。它不是 React/useEffect、Monaco 浏览器运行时、WebView 或原生退出验收。字体／worker 的 74 资源切片没有在本轮启动验证。
