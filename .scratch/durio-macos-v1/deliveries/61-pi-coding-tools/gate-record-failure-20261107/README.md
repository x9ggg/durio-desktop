# 61：缓冲门控记录失败后的实际终态回归

真实 Manager→Gateway→Pi→宿主 write 路径，只让合成核心库的 `buffer_decision INSERT` 失败。Run 已失败且 trace gap 保留原 `injected gate failure`，文件没有变化、上游请求1次、命令派发0次；ToolCall 却仍为 `Running`，`endedAt`、`supervisorPid`、grant 都为空。结果记录本身没有被本次故障注入禁止，已知未派发的操作应保存 `NotStarted`。

`actual-red/` 是自然退出101的唯一精确失败用例，receipt `TEST_FAILED`，输入261份前后相同；`actual-red.audit.json` 为 `RESOURCE_VALID`。正常释放与 Fx shutdown、Gateway/监督器及 FakeUpstream owned 身份结束、无在途Attempt/终端/额外PID清理等证明发生在业务断言前；wrapper signals_sent为0。实际worker SHA为 `8337ff6719bff9ac16254e8f245edf42e750581ce68c035c8038cf77cb7c02f1`。

产品源 `7511556b0ad9dca8beea66c043e0fa7a6c8e6989`，实际receipt Git HEAD `229a53008f6554df0dfdcfb5ee80db7832a734e6`；集成 `802cf389` 的产品与其相同。完整绑定、原始包位置及逐字复制哈希见 `origin.json`，源补丁、manifest和协调者实际核对同目录保存。原worktree保留完整准备包、实际执行包、运行时清单与冻结worker；完整新归档已提交为 `021a6d84a73faf7fd389efd2a96e1af88398c07d`，等待独立整合；不把收尾提交冒充执行身份。

`first-preflight/` 是此前构建前空间不足的 `INCOMPLETE`／exit125，原audit为INVALID；没有启动Cargo或fixture，不算业务RED。原件保留，后续没有弱化业务断言。当前未运行F2变异，不能在失败业务基线上记K。

61本地重新open，原接受/关闭及历史K/S/INVALID不改写。fresh实现者修复同一真实失败来源，复用57的记录不变量及现有接口，覆盖必要记录再次失败，保证不派发/不重试/不虚构落库。修复、必要检查与独立整合核对后再关闭。没有真实Provider、Keychain、签名、TCC、默认开发数据或P1阶段验收结论。
