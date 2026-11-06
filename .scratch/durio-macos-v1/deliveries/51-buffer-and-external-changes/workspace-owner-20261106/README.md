# 51：切换 Workspace 后旧缓冲草稿归属回归

协调者于2026-11-06在未修改产品的集成 `9a7e15f98c96efae1587924073c0e9f8237fe60c` 复现。沿用现有编辑器 bench，以w1打开和编辑文件，切到w2后再次persist，再通过原有普通关闭/丢弃入口处理。实际put与drop都传w2，期望保持旧缓冲w1。

[原始RED](checks/integrated-red/receipt.json)为精确1测试TEST_FAILED，无timeout/signal，输入前后相同，原始产物哈希已核对。它不依赖73新增quit API；[源码与夹具绑定](source-binding.json)保留来自73初次发现的fixture指针与哈希。产品文件未改。

这证明前端向宿主传递的草稿归属错误；尚未用真实Host/核心库复现其恢复结果，不扩大为所有历史草稿已损坏。当前Workspace之外的保存被宿主保护拒绝是另一项既有事实，不据此放宽权限或自动切Workspace。本修复应以明确缓冲归属、在途工作和草稿恢复为范围；必要的跨模块实证由fresh implementer完成。

51重新打开，原关闭与证据保留。73可继续独立退出控制准备，但完成前需合入修复并验证交叉；74资源准备仍不解除73前置。未调用模型/凭证/原生界面或真实默认数据区，未push/main/GitHub。
