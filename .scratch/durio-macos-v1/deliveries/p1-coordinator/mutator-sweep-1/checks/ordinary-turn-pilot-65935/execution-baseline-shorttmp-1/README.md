# short-TMPDIR 单次 baseline：有效 PASS，窗口已释放

本次获得单独的新 baseline 窗口，未包含四个 mutants。启动前 `preflight.json` 核对固定 HEAD `65935cf00aea828eb946e307f59759d091f88335`、所有 source／fixture／runtime／新 wrapper／环境／计划／driver／身份 hash、短根 owner／gid／device／inode／0700／非 symlink、74／71 字节 socket 保守上界、共享 target 无使用及 5.5338 GiB 空间。实际只执行 `baseline-command-shorttmp.json` 到新的 `runs/shorttmp/baseline/`。

实际开始 `2026-11-06T11:44:12.328Z`，结束 `2026-11-06T11:44:15.823Z`。receipt 为 PASS，唯一完整测试名命中且通过，inputs 前后稳定、无 timeout／signal／snapshotError。原始 receipt SHA256：`bb0d095093d7e18d7cc07d393b6c3530621ac057e48442f7f8cb8619801e8e0d`。

默认捕获的本测试 stdout 区块中有且仅有一条 `measurement_fixture_complete`，明确：

- `after_fx_shutdown=true`、`all_runs_terminal=true`、`no_inflight_attempts=true`。
- 一个实际 Run 的状态为 Completed；测试在完整收尾后也通过了有限 SYNTHETIC_MODEL_REPLY 断言。
- `no_tools=true`、`no_terminals=true`。
- `registered_before=[]`、`registered_after=[]`，如实表明该真实 Gateway 场景没有登记的 fake_guard 进程；未把它外推为所有系统进程的证明。
- `extra_pid_cleanup=false`，无 fixture invalid 标记。

外层为 `command_complete`、exit_code=0、signals_sent=0，无任何 invalid／interrupted 标记。这仅表示没有额外 wrapper 清理；真实 self_check／Gateway／Supervisor／FakeUpstream 的原 owned Child 正常信号策略未改，未声称系统没有发信号。

`review.json` 保存完整 proof 归属、外层事件、receipt SHA 和核对。结束后所有 source／fixture／runtime hash 与短根身份仍匹配，随后已明确向协调者释放 Rust 窗口。首个 long-TMPDIR SUN_LEN startup INVALID 及其 driver／环境／计划／raw 原件保留；没有盲目重跑，没有执行任何 mutant，也未提交或改动 HEAD。

四个单点只有准备材料，须协调者在本有效 baseline 上另行决定和授予实际窗口。后续只能使用本次 shorttmp baseline 与相同新 wrapper／argv／inputs／环境／HEAD 比较，不能使用先前的 long-TMPDIR INVALID 或不同 argv 的回执。
