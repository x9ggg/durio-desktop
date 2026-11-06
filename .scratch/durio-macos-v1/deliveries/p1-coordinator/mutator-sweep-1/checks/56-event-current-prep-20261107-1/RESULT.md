# 56：两个事件冲突分支均有效 KILLED，恢复通过

固定产品源为 `017b0a5b1eb6da79bf5c81d1f42c77198632d477`；六次实际检查的 Git 身份为纯准备提交 `f6672e8feb24f74c8df4eed210e3669c47a2cdbd`。只执行两个 exact FQN，各自新 baseline、一个 bool 单点、同源 restored。完整结果与原始证据见 [RESULT.json](execution-root-1/RESULT.json)。

| 场景 / 旧 ordinal | 可观察行为 | 新 baseline | 单点 | restored | compare |
| --- | --- | --- | --- | --- | --- |
| 活动 Run 冲突 / 50 | 同序号异内容不生效，原 Run 记录 trace gap | PASS | 自然 exit101；缺失 gap 命中本目标断言 | PASS | KILLED |
| 完成 Run 的迟到冲突 / 51 | 已完成结果不新增 gap，迟到输出不生效 | PASS | 自然 exit101；错误新增 gap 命中本目标断言 | PASS | KILLED |

每个变异只改变 `run_manager.rs::event_fault` 中一个 bool，339 个输入除该单点外相同，运行前后稳定。六份 receipt、18 份原始 plan/stdout/stderr、两份 compare 与每次资源审计均已回读 SHA。两个恢复的实际 binary 都与新 baseline 相同：`d6e8bb05c36d426987b5455d31101f4d3c94974b2b5c5f48a4590046d4268703`；三个不同实际测试 binary 已按 gzip 原字节保存并解压校验。旧结果与原 62 点台账没有覆盖。

事件经过真实控制 socket/token/hello/welcome/RunManager 入口。来源是脚本化协议 Gateway，**不是 Pi SDK**；没有模型请求或真实 Provider。活动场景通过 seq3 的提交与此前 ACK2，完成场景通过 seq4 的提交与此前 ACK3 证明冲突帧已经被消费；未等待目标 gap 变化，也未用轮询超时、外部信号或编译错误当作 K。

业务快照后，先正常 `Fx.shutdown`，再核对实际拥有的 Gateway、FakeUpstream、自检 Supervisor 的 PID 与启动身份已结束，以及零 live Run / ToolCall / Terminal / Attempt / 执行槽 / 待收束对象、监督器临时目录为空，最后才作业务断言。无额外裸 PID / 组清理。源码恢复至完整 332 份 baseline 输入；[Rust 窗口已释放](execution-root-1/rust-release.json)。

运行环境只有独立固定 Node v26.13.0 和 builtin 脚本，Pi/npm 复制为 0；正常 Cargo/rustc/cache、jobs2/incremental0/threads1、offline/locked、合成账户 home 与本轮已批准本机 TLS 范围。Supervisor 使用正常构建入口，保存实际文件 SHA；不把事后 hash 扩成所有缓存组件都独立重编的证明。

第一次 root 预检在 `mkdir` 遇到已由准备阶段建立的空父目录时停止，尚未变更源、target 或运行 fixture；[过程说明](execution-root-1/preflight-first-note.json)明确是工具错误摘要。确认父目录为空后继续。后续只有一个 desktop test fingerprint hash 被失效，原 binary/dep-info/fingerprint 均先保存，未执行 package clean 或移除外部依赖。

本结果仅证明上述两点，不能替代其他剩余变异、Pi 工具循环、原生界面、Tier A 或 P1 整体验收。未推送、未合主线、未写 GitHub。
