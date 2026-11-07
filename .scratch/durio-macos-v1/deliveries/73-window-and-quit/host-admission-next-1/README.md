# 下一有限 Rust 窗口：冻结输入与资源流程

基点 INT `017b0a5b1eb6da79bf5c81d1f42c77198632d477`；实际未提交 169 个输入文件逐字节复制于 `source/`，各 SHA/mode/bytes 与 12 个 exact FQN 计划在 `binding.json`。binding SHA `2bae8f274d049b2f5cfcdc84f1f6801d3481ac836dd19b85338ae91950aca086`。`tracked-wip.patch` 是相对当前 HEAD 的 tracked diff，另有未跟踪 lifecycle / launch / tests 的实际 source 字节；不能称 HEAD 树相同。此包尚未执行 Rust。

建议先跑前两个 RED，随后同一冻结输入跑六个已有 RED 的 GREEN、两个已先行活动 control 和两个 Terminal GREEN。每项先 exact --list 命中恰一名，再固定 Node 直连 evidence 新目录；首 list 额外输出 Cargo artifact JSON 以核对实际本地包 manifest、feature 与 worker。增量0 / jobs2 / threads1 / `PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN=error`。不自动 full/native，不并行改这 169 份输入。

## 新的两个 RED

1. `model-cancel-epoch`：真实 Gateway / RunManager / Relay，BeforeDecision 回调先 confirm 再 cancel；旧请求在第一次 body 等待后进入最终判定，必须零 upstream 发送、无已发送 ModelRequest。之后独立新 Run 必须恰一请求。当前生产仍只有最终同步 Lifecycle.decide，没有跨 await 的 model Admission；未提前修这个缺口。Fx 明确 `extra_cleanup=false`；正常 Gateway.shutdown / Hub.close+completion / 自己拥有的 FakeUpstream Child kill+wait 后，按已捕获 pid+started_micros 只读核对，再断言业务结果。
2. `host-all-workspaces`：真实 Host 的 self_check、Gateway、两个自建 Workspace、两个 Pipes。合成工具链候选通过消费者 Host 自己的 Locations.inspect 再正常 register；只读取两个确切合成命令，不调用真实登录 shell / HOME discover，不改 DB 绕过执行校验。先捕获 Gateway、两个 supervisor 与 command 的 pid+started_micros；request / repeat / cancel 后给同一实例输入 go，必须真实 exit7；10 秒超时 exit91 是夹具失败。Host.shutdown、报告和身份结束检查先于资源枚举断言。`Host.quit_resources` 仍空 stub，预期实际两个实例缺失。上次工具链 ResourceReplaced 的 INVALID 原件保留。

## 已有最小实现的 GREEN 与直接对照

六项为 Run 受理、Tool 最终派发、Relay 最终发送、keep_service 接管、失败握手 collection、取消握手所有权。先行 Tool exit5/输出/Collected 与先行 Model 已发送真实结束是两个 control。最后两项 Terminal 验证握手等待确认、确认后取消不复活旧 ticket，真实 Hub/log/launch 完成且捕获身份结束后才断言。

`lifecycle.rs` 的单一锁保护 accepting / epoch / QuitView；Admission 持 Arc 和受理 epoch，确认递增 epoch，cancel 不退回旧 epoch。Run、工具最终交出、Relay.decide 与 keep_service 共用同一外层锁序；Terminal 保留第一次 await 前的原 Admission，传给真实 fork 与最终登记。

`supervisor/launch.rs` 将 Child/token 的所有权留在 Hub 登记的 Launch Join 中；调用者只等 oneshot。取消调用、epoch 失效、Hub close 都由受管任务收束并保留结果。observe/reap 得到的首份 Collected 直接登记，不再次 terminate 覆盖；pending 删除匹配原 token。成功后的 Channel / Log Join 仍归 Hub。取消握手旧用例仅 pid 的只读检查没有 start 身份，此限制保留；不外推为全部 Run.drive / Relay Join 已覆盖。

## 窗口前与退出边界

重新只读核对 ps / 本树 target handles / >=5GiB 空间 / 固定 Node / Gateway 运行依赖与源码稳定。普通 platform 源差异为空；不能只凭 mtime 声称共享 target 所有变体正确。若首 exact list 暴露具体本地包来源不符，保留编译失败，先报告；不清外部依赖、全 target 或已固定产物。

所有账户/data/exec/Workspace/Library/Keychains 都是自建 TempDir，保留真实 self_check；正常 platform 不改。Host/Relay 的合成 HTTPS 使用本轮已批准的内存 CA/localhost、仅测试 client 信任；不含 Keychain、系统信任、签名、真实 Provider 或默认数据访问。

本窗口仅验证这 12 个入口，完成后释放。完整 stop-owned / final-commit / cancel 两序、持久退出事实、其余 Join 以及原生 GREEN 仍是后续范围，不能从本窗口通过外推。
