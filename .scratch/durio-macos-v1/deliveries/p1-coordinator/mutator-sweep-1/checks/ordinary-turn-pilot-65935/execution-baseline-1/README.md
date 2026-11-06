# 首次 ordinary baseline：startup INVALID，原件保留

本次只获单次正常 baseline 窗口，不含四个 mutants。启动前核对固定 HEAD `65935cf00aea828eb946e307f59759d091f88335`、所有 root／worker／helper／command／runtime／evidence hash、共享 target 无使用及 5.4653 GiB 空间，实际执行原 `baseline-command.json`。

原始证据位于 `../runs/baseline/`。开始 `2026-11-06T11:11:47.044Z`，结束 `2026-11-06T11:12:37.224Z`；cargo 编译完成，精确命中一个测试。receipt 原判 `TEST_FAILED` 不改写；测量结论为 **INVALID**。

失败发生在 Fx 构造的 `tests.rs:185`：`SupervisorHub::start(...).unwrap()` 收到 `InvalidInput: path must be shorter than SUN_LEN`。我在准备时把 TMPDIR 设在很长的 worker 路径下，遗漏了 Unix-domain socket 的长度约束。该 TMPDIR 基路径已有 140 字节，加最小临时目录和 `run/supervisor.sock` 后至少 162 字节；`diagnosis.json` 保存计算与示例路径。这是测量环境 startup 失败，不是产品变异的行为证据。

此时尚未进入 self_check、RunManager 构造或测试 body；没有 `measurement_fixture_complete`，也没有取得 Run／Attempt／Tool／Terminal／登记 fake 的完整 proof。因此不得从这个 TEST_FAILED 推导 K、正常基线或安全 gate 已通过。

外层为正常 `command_complete`、exit_code=101、signals_sent=0，无 wrapper 额外清理。生产正常拥有 Child 的 drop／信号策略未改，未声称系统没有任何信号。源码、worker fixture 与 runtime hash 均保持原值，输入前后稳定。原始 receipt SHA256：`7b00d8ac31d08837a11ff1e04fa76a1938cd2cb15c2dd992c92b92d33c721226`。

已明确释放当前 Rust 窗口；没有重跑、没有启动 mutant，没有在失败后修改 fixture／命令／环境，也没有归档提交或改动 HEAD。最小后续建议仅为短路径的自建私有 TMPDIR，并把该临时根的归属／cwd 纳入原逐 PID TERM 监督边界；须先由协调者审阅并另给 baseline 窗口，不能用本次 INVALID 作比较基线。当前仅保留诊断，不应用该建议。
