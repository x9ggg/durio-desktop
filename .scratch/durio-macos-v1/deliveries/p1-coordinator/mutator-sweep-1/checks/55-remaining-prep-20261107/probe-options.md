# probe 剩余点：保持未测，另列结构性取舍

当前产品 pin `7511556b0ad9dca8beea66c043e0fa7a6c8e6989` 的原点是 `SupervisorHub::probe` 中 `set_nonblocking(true)` 的 `true → false`。本包没有执行该点、没有产品改动、没有 K／S。原函数与单点原字节映射仍保留。

## 独立线程唤醒不足以支持 K

已讨论的有限方案是在真实边界 loopback 命令返回后，观察并 `try_clone` 同一个 listener，由独立 OS 线程在 `self_check` 未完成时连接它。保持克隆可避免监听端口关闭后被其他 socket 重用；完成通知、join、drop 能约束资源生命周期，也不需要读取变异字节或 nonblocking flag。

但连接本身会使 `accept()` 得到 `Ok`。因此随后 `IsolationCheck::Failed` 是夹具注入连接的结果，不能独立证明变异导致的业务失败。仅因计时未完成而触发唤醒，随后改用业务诊断称 K，仍是把 timeout 改名。root 已明确不接受此结论；本包不生成执行计划。外层 timeout／TERM／KILL／无类型检查均不是 K。

## 两种删去手工 bool 的结构方案

只读参考当前 `Cargo.lock` 固定的 Tokio `1.54.1`、Mio `1.2.4` 与 futures-util `0.3.34`。第一方本地注册表源码与 `.crate` 归档 checksum 的核对见 `probe-primary-sources.json`、`probe-primary-sources-detail.json`：归档 SHA 与当前 lock 相同，读取的每个源码文件与归档中同名 member 原字节一致。没有运行 Cargo 或解包写目录。线上精确版本 docs.rs 页面本轮不能经浏览工具取得；没有引用不可达网页来声称执行证据。

| 方案 | 观察与保留条件 | 当前结论 |
| --- | --- | --- |
| Tokio listener + `accept().now_or_never()` | `FutureExt` 只 poll 一次。Tokio `accept` 先走 reactor readiness；内核已排队连接是否在该次 poll 被观察，可能受 readiness 通知时序影响。需真实已排队阳性证明，不能只看拒绝阴性通过 | 暂不建议直接替换原立即内核队列检查 |
| Tokio listener + `into_std()` + 原立即 `accept()` | `TcpListener::bind` 创建 Mio listener；`into_std` API 明确其结果仍为非阻塞。进入 std 后保持原来的单次立即 `accept().is_ok()`，不用手工 nonblocking bool，也不引入产品 deadline | 较保守的待审重构方向，尚未实施或验证 |

第二种方案的形状仅作审阅，不是已应用补丁：

```rust
let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
let port = listener.local_addr()?.port();
let loopback = run(format!("exec 3<>/dev/tcp/127.0.0.1/{port}")).await;
let listener = listener.into_std()?;
if listener.accept().is_ok() {
    return Err("边界内的命令连上了 loopback".into());
}
refused("loopback", loopback)
```

实际改动必须保留原错误诊断的上下文，而非直接照抄这里的 `?`。不得通过 `from_std` 再包装旧 blocking listener；Tokio 对此要求调用方自己保证 nonblocking，会保留原问题。

## 锁定实现与所有权依据

- [Tokio 1.54.1 listener](</Users/nineofour/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/tokio-1.54.1/src/net/tcp/listener.rs:122>) 的 `bind_addr` 直接调用 Mio 的 listener 构造；[Mio 1.2.4 bind](</Users/nineofour/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/mio-1.2.4/src/net/tcp/listener.rs:67>) 通过 `new_for_addr` 建 socket 再 bind/listen。[macOS 路径](</Users/nineofour/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/mio-1.2.4/src/sys/unix/net.rs:58>) 在返回 socket 之前以 `fcntl(F_SETFL, O_NONBLOCK)` 设置非阻塞；失败关闭自有 socket 并返回错误。
- [Tokio `into_std` API 与实现](</Users/nineofour/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/tokio-1.54.1/src/net/tcp/listener.rs:251>) 明确返回的 std listener 仍为 nonblocking；实现消费 `self`，取出底层 Mio listener，再转移同一个 raw fd 给 std owner。[PollEvented::into_inner](</Users/nineofour/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/tokio-1.54.1/src/io/poll_evented.rs:135>) 只注销 reactor 登记并返回原 I/O 对象，不重新 bind、不创建第二个 socket。
- 因而这里关于 **同一内核 accept queue、连续端口所有权、无重新绑定窗口** 的判断来自上述 fd 所有权转移链；它是静态行为保持依据，尚非本产品运行证明。继续使用原 std 单次 accept，不引入“等待一次 readiness 通知才能看到队列”的差异。
- [Tokio accept](</Users/nineofour/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/tokio-1.54.1/src/net/tcp/listener.rs:162>) 经 `registration().async_io`；[FutureExt::now_or_never](</Users/nineofour/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/futures-util-0.3.34/src/future/future/mod.rs:590>) 使用 noop waker 只 poll 一次。这是剔除一次 poll 方案的依据，不能用“异步 API 一定能看到已排队连接”代替验证。

## 若以后批准重构，必需的两个真实行为

- 队列阳性：在真实产品 probe 的接收判断入口，为该次自有 listener 提供已握手的真实连接并保持它，确认产品返回实际连接被检测的失败诊断；通过同一 socket 的身份与正常 drop 排除端口复用。接缝只提供受控输入，不替换 accept，也不把单独测 std/Tokio 库当产品验收。
- 边界阴性：真实 `SupervisorHub::self_check` 仍经真实 Supervisor 和 Seatbelt 运行范围内阳性、合成应用数据／account-home 拒绝以及 loopback 拒绝；必须正常返回并收束 owned 资源。没有产品新增 deadline。

两类行为需要在同一将要交付的产品源上保存有效基线与相关检查。现有有限测量的静态结果不能替代它们。若原 bool 位点随结构改动消失，只能把该旧位点记为 `retired` 并记录替代实现和真实行为证据，不能追记为 KILLED。
