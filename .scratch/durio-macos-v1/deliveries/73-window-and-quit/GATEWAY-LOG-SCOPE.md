# Gateway 日志切片：共享缓存适用性限定

保留 checks/gateway-log-list、gateway-log-red、gateway-log-green-1/2、gateway-log-control-1..4 及 gateway-log-green-worker 原件，不修改原 verdict 或 raw hash。

- 原 RED 确实经真实 Host 和自建 gateway.log 目录触发 open 的 EISDIR，随后 marker 被错误清空；raw 中有实际诊断。GREEN-1 是新返回报告与旧测试 Ok(()) 模式不匹配的 COMPILE_ERROR，不算 GREEN。GREEN-2 与四个正常日志/解除对照实际运行通过。
- 51 随后在同一暖 target 的正常账户对照发现 native73 合成 Platform 被缓存复用。本票固定 GREEN worker 的 strings 也含 /private/tmp/d73q1/account-home，确认编译环境并非全部正常产品输入。上述原始行为观测保留，但不能把这些 receipt 的文件哈希稳定性表述为正常产品所有编译输入均适用；正常源码验证待失效缓存后重验。
- native73 的受控壳本来就明确修改账户 home，其独立源/guard/包/进程绑定不因此失效；原生最小退出 RED 仍仅覆盖该合成壳，属于 REQUIREMENT_FAILED，不冒充自动 TEST_FAILED。
- root/fix51 已保留污染 worker/rlib 并通过源 mtime 失效强制原源重编，精确实际账户对照 PASS；后续完整 hook 由协调者记录。本票不将后来重编追认为旧 worker 字节，也不重写最初失败。
- 后续 native Green 使用独立 target，正常产品回归显式核对实际平台与本次源。当前固定的原生包、监督器、guard worker 与 product GREEN worker 已分别保存在独立交付路径，避免同名编译覆盖。
