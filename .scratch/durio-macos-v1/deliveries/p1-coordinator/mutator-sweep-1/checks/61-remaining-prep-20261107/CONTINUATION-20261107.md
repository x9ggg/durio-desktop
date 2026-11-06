# #61 剩余测量续做与新产品绑定

当前最小可执行候选为 [bound-7511556b-1](bound-7511556b-1/)，**原8点静态包已绑定；独立F2在baseline-2捕捉到有效业务RED并停止F2，变异尚未执行**。产品 pin `7511556b0ad9dca8beea66c043e0fa7a6c8e6989`，本树本地合入提交 `4ef1ad08c36e6aa8bdce6935911ac6e6ff9b895a`。非 `.scratch` 产品内容与该 pin 相同；没有修改产品实现。

原 [README](README.md)、两个 `bound-017b0a5b-*` 和前代理模板保持原件。新 [rebind 模板](rebind-7511556b-templates/) 只适配 pin 57 已提交的 `test_account_home`／`FakeUpstream::owned_pid`，继续移除本测量 Fx 的额外裸 PID／进程组／数据库枚举清理，复用正常产品 owned Child 收束。

## 下一 Rust 窗口的最小交付

优先执行 [commands.json](bound-7511556b-1/commands.json) 的 `F2-record-failure-terminal`／`baseline`，精确 FQN：

```text
run_manager::tests::measurement_file_remaining::an_unrecordable_real_pi_buffer_gate_finishes_its_undispatched_tool_call
```

计划及逐参数命令均由包内 `commands.json` 固定。独立回归依然要求未派发 ToolCall 为 `NotStarted`；原始 `Running` 作为真实业务失败保留，不提前归为资源 INVALID，也不弱化断言。有效 RED 必须在正常释放／shutdown 与完整资源／artifact audit 后确认；一旦有效失败，停止 F2，交 fresh 产品修复代理。F2-choice／F2-record-failure 仍有独立回归 PASS 与 audit 前置。

该最小包仍只有原 8 点／5 场景与独立回归，没有混入本轮新增扩展。静态报告：[static-verify-7511556b-1.json](static-verify-7511556b-1.json)：334 源文件、21,999 runtime 文件、597 链接、20 个补丁正反检查、22 份计划、6 个精确 FQN。Runtime 来源仍是历史 F1 安装闭包的私有 APFS clone；旧安装 lock 与当前源码 lock 分开记录，不声称按当前 lock 重新安装。没有下载或安装依赖。

Seal 仅写入 ignored worker 的实际提交 HEAD，不授权 runtime。root 仍须逐阶段指定精确 FQN／variant 和独占 target 窗口；当前 `runtime_authorized=false`，实际执行入口静态拒绝 125。共享 Rust target 至今只作为路径字符串，没有 stat、列目录、读写或清理；≥4 GiB 仍仅为每次新 build 前资源门槛。

## 其余 12 点

新增源码候选独立保存在 [extension-candidates-20261107-1](extension-candidates-20261107-1/README.md)，不阻塞最小 F2 包。源语法核对在旧 pin `017b0a5b` 的独立 source-only worker 上完成，**尚未绑定新 pin、未编译或运行**；RM56／57 仅是等待实际编译的控制候选，不记 K。

授权继续限定合成 Workspace／数据区／凭证／假上游；无 push、main、GitHub、真实模型、Keychain、系统信任、签名、TCC 或默认开发数据操作。

## 当前真实结果（第二个独占窗口）

[独立F2真实RED与release](runtime-window-F2-20261107-2/README.md)：baseline-2恰好1个目标失败，原audit RESOURCE_VALID。未派发ToolCall仍Running、应该NotStarted；自然清理和PID/start审计完成后才断言，wrapper信号0。UTC22:44:57已release，fresh Rust0／target handles0／0700短根空，runtime重新false。F2组不再继续，交fresh产品修复；首空间guard INVALID原件保留。

[完整扩展新pin静态包](extension-candidates-20261107-2/README.md) 已另建bound-extension-7511556b-1，338源／53计划／13FQN，仍未编译或执行，也未seal。18行为点与2编译控制需要修复后的新产品pin重绑，不能以静态PASS或旧pin结果替代。
