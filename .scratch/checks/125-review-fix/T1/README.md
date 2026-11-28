# T1 证据说明

- `red`／`green`：清理时的自由文本。
- `late-red`／`late-green`：清理之后才结束的 Attempt 不写回错误说明。`invalid-red-passed-through-view` 断言的是视图（视图本就遮蔽已清理 Run 的内容）；`invalid-red-assertion-missing` 是格式化后断言没插进去，两者都不算 RED。
