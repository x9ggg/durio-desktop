# 73 实施交付：关窗继续与协调退出

普通关窗隐藏原窗口，重开显示同一 WebView。应用退出先处理最新缓冲，再由 Host 协调当前及历史未决对象。首次确认未收束时应用保持打开；只有用户再次选择“仍然退出”才结束，并把未知事实交给下次启动核对。

AppKit 的同步退出判定和 Tauri 退出请求进入同一可取消流程。退出面板逐文件保存或不保存，并检查 Monaco 身份、修订及仍在途的草稿操作；失败保留内容。Host 以同一个受理门禁截住旧异步工作，确认后按捕获身份停止各 Workspace 的 Run、工具、模型请求、终端和后台作业。报告来自真实回收、日志、任务结果和持久记录。取消前尚未停止的活动继续，取消后不会复活已停止活动。72-A 逐对象解除仍是独立的用户事实。

| 票 73 验收项 | 实际证据 |
| --- | --- |
| 1. 关窗续存，重开只恢复视图 | [q2 活资源](checks/native-green-active-1/) 的真实 Cmd-W／红钮后，同 App、Run、终端与 Job 身份持续，原 Job HTTP 200；[q3 同一实例重开](metrics-native-1/observed-1/) 从真实 File 菜单关窗、Finder 打开确切包，原 App 与 Gateway PID/启动时刻不变，同一 Monaco 内容恢复，且 [Reopen 分支实际命中](metrics-native-1/observed-1/actual-callback-hits.json)。q3 未配置模型。这两轮各自成立。 |
| 2. 逐项处理缓冲及活动，取消保留真实状态 | [q2 正常退出](checks/native-green-clean-1/) 的实际 Cmd-Q／应用菜单均出现确认；取消保留 Monaco，最后输入到 Cmd-Q 的工具窗口 265ms，保存文件读取到最后字节，明确不保存的文件保持原磁盘内容。[在途草稿顺序](checks/quit-debounce-green/) 与 [最终提交期间的真实编辑器门禁](checks/quit-committing-verification-1.json) 另有自动回归。q2 活资源在 Review 与取消后仍无停止记录。 |
| 3. 按真实结果收束，保留未决 | [最终 Host 入口](checks/host-final-verified-1/) 证明 cancel/commit 两序、调用者消失后仍由 Host 发布实际结果、晚持久失败可见；[部分停止失败](checks/history-partial-verification-1.json) 仍尝试独立对象。[Relay](checks/relay-parent-verification-1.json)、[工具与作业](checks/consumer-joins-verification-1.json)、[监督器握手](checks/handshake-join-verification-1.json) 及 [Follow/Drive](checks/task-joins-verification-1.json) 等回归分别等真实完成任务。q2 实际首次确认后 Run aborted，Job 与终端分别 exit 8／7 且实际 Collected、非强制；已发送但未收到响应的模型尝试使应用保留未决界面。 |
| 4. 强退、重启核对及零重放 | [q2 显式强退](checks/native-green-active-1/) 由用户点击“仍然退出”触发 App 自然结束，保留异常标记；[同合成数据区启动](checks/native-green-reopen-1/) 读取同一旧 request/sent、无 response，显示未记录，无新增模型请求及工具／Job 重放。[真实 held Attempt 用例](checks/host-final-verified-1/) 验证 force 可在上游仍被扣住时完成，旧普通收束仅在已完成并发布 Pending 后才可作为 force 的 prior。 |
| 5. 自动与实际 macOS 窗口验证 | [原始 Cmd-Q RED](checks/native-red-observation-1/) 是脏 Monaco 后直接自然退出、未要求确认。修复后的 [q2 原生观察](native-green-2/README.md) 覆盖脏缓冲、活后台服务、取消、未决和强退；q3 提供最终回调拆分后的 [原始 AX 与真实原生计数](metrics-native-1/observed-1/)。自动验证见 [实施日志](LOG.md) 和 [质量报告](QUALITY.md)。 |

实际 Dock 重开与 Dock Quit 未观察到；Finder 打开不作为 Dock 证据。q2 历史态重开也不作为活 Run 重开的证据。q2 与 q3 都使用独立短 identifier、受管进程和隔离的 data/cache/account-home。未使用默认开发数据、真实 Provider／Keychain 凭证、应用签名或 TCC；不作为 Tier A 或整项 P1 的验收。[独立窄范围审阅](../p1-coordinator/review-73-reopen-scope-20261107/REVIEW.md) 区分了规格要求与执行手段。各构建失败、工具观测不完整和有限变异的首比较失败均原样保留。没有可用的旧 final API 做真实前置业务失败，新增入口的真实控制用例先编写，未把缺 API 的编译失败算作 RED。

产品提交 `28ef9f08f80ad2ad3bbdf7125cf1ffc779639841` 的[正常提交钩子](checks/normal-hook-2/commit.result.json)通过了协议同步、格式、文档、类型、Clippy 及全量测试：Desktop 402、Gateway 48、夹具 125、Rust 982 通过，Rust 25 项忽略、0 失败。[首次钩子](checks/normal-hook-1/)三条 Clippy 诊断仅涉及测试写法，修正后产品逻辑和原生构建来源不变。随后[合入集成纯档案](checks/final-docs-merge-1/result.json)，6 路径均属协调记录，保留原代码提交及检查身份。

[质量报告](QUALITY.md)记录 C8 109 项相关测试、真实 Host LLVM 143 项、原生 q3 实际回调和协议生成器计数。221 个新增或改动 Rust 函数 CRAP 均低于 10，最高 9.1；原有同字节的 24 个高值完整保留，原始整文件命令仍返回 2。Dryer 0.8 仅报告两个未改的旧包装。实际 CLI 的一项 TypeScript 与一项 Rust 变异均有真实业务失败及正常恢复；不将有限变异视为穷举。

[本地原件索引](LOCAL-EVIDENCE.json) 给出原工作树内保留的逐文件 SHA256。原始日志、回执、差异、质量报告及覆盖索引随分支交付；体积较大的 App/worker、原始 profile 与部分重复阶段源快照仍在实施树，按索引读取。不同阶段只按各自实际输入和作用范围复用，未追认为同一个 HEAD。
