# 01b4ce0d 静态重绑模板

`prepare.py` 仅从已验证产品 pin 生成新 source-only worker、测量夹具、19 个单点补丁及 11 组计划，复用已冻结私有 runtime manifest／闭包。没有 Rust／native parser／fixture／共享 target 操作；每次要求新的 worker／out 路径。

`verify_static.py` 只做源 SHA／mode、19 个补丁正反 check、49 份计划的参数一致性、有限解析链接及 Python AST 检查，不运行 execution guard。`seal.py` 只把正常提交后的 clean HEAD 写入 ignored worker，runtime gate 保持 false。

`command.py` 的 900s `Popen`、外层最大计时和逐正 PID 完整身份 TERM 边界继承已整合的 55 controller v2；`execute_one.py` 没有队列、变异或清理。当前 `cargo/rustc` 身份 null，实际窗口必须 fresh 填充；静态准备从不授予执行权。

当前生成包：[bound-extension-01b4ce0d-1](../bound-extension-01b4ce0d-1/README.md)。输入只在实质变化时重绑／重验；旧 017b／751／真实 F2 RED 及原模板不修改。
