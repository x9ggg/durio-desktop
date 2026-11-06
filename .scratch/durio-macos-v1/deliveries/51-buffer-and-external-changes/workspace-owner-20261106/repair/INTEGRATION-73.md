# 51 与 73 的合并不变量

双方修改 `editorView.ts`，协调记录已发给 73 执行者。最终由 fresh merger 合入；本树不写 73 或集成工作树。

1. 保留 51 的 `Tab.workspaceId`、Workspace epoch、`currentTab` 身份规则以及所有 fresh／restore／reload／move/carry owner 参数。路径不是 Workspace 或 buffer 的完整身份。
2. 保留 73 的按 key 串行 `draftTask`、迟到 put/save/drop 失败处理和 prepareQuit barrier。wrapper 必须在受理时捕获 owner、generation、文件实例和所需 snapshot；排队执行后不能仅按 path 重新 find 到新 owner／新 buffer。完成 patch 同样只作用于受理对象。
3. 73 的普通 close(save/discard) 与 quit 选择保留 generation／file／revision／EOL 重验。51 的 saveTab 在宿主结果采用前核对原身份，verify 可合法静默 reload；真实已写入成功与是否允许关闭是不同结论，不能因新代缓冲干净便关闭它。
4. 保存旧 Workspace 的普通／退出路径继续受到宿主当前 root 限制；不把 owner 修复变成自动切换或跨 Workspace 写权限。退出的“保留草稿”必须写原 owner，不能移到当前选择。
5. SaveAs 的成功采用由 51 的 `saveAsChange` 核对选择、buffer 身份及编辑 mark；迟到成功只说明实际另存结果，保留现有缓冲和最新草稿。稳定完成时新标签先同步建立请求 owner，再等待原 owner 的旧 draft 删除；合入队列时保留此顺序含义，不能 await 后重新读取当前 Workspace。
6. 改名的 redraft 带 `before`／`after: Tab`；旧删除使用 before owner，等待之后只为仍是 after 身份的 buffer 持久化旧 snapshot。发送／宿主门控按 owner 和每次等待后的 epoch 核对。

交叉复验至少沿用现有真实入口：w1 编辑 → 切 w2 → 普通 discard、退出 keep drafts、退出 save（保留 outside 拒绝）；迟到 put 后新 owner 同 path；同 Workspace 关闭重开同 path；SaveAs 等待期间切换、等待旧 drop 后再切换、SaveAs 期间新编辑；rename 等待旧 drop 后替换目标 buffer；正常 close/save 与 prepareQuit 等待期间出现新模型或新 revision。先复用不变函数证据，再对合并冲突或队列包装改变的输入运行受影响检查，不以重复全量替代具体交叉断言。
