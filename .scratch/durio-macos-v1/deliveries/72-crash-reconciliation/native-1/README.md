# 票 72 原生强杀／重开补证（2026-11-06）

## 结论与对象

本轮补齐原生 Tauri 进程的受控强杀／重开观察：已受理记录保留、未知效果不补造、写入归属在收束后释放、终端实例结果未知、旧待批审批失效、明确继续才建立新 Run。另证明旧合成授权快照仍在时，较新的规则删除事实在重开与最终派发点有效。全部模型请求使用本机假上游和合成凭证，无真实 Keychain／模型／签名身份／TCC 操作。

**本轮发生非预期默认数据区启动并迁移**，详见 [incident.md](incident.md)。该启动不算验收证据，真实默认区未再读取或复原。后续观察仅使用以下专属受保护壳。

产品来源 HEAD `f8ecb20c86a952441f12d9086d426b230f5d8861`；产品源未修改。观察壳 package 为 `durio-desktop-native72`，Tauri identifier 为 `app.durio.desktop.dev.native72`；前端、Gateway、Store、RunManager 与来源相同，新增的仅测试前置守卫在 `Host::launch` 与数据区 acquire **之前**验证 Tauri 实际解析的 data/cache 双路径。`test-shell.patch`、`native72_guard.rs`、`test-shell-source-hashes-final.json` 记录差异和来源。二进制哈希见 `test-shell-pinned.json`。本轮只证明加了路径前置守卫的 debug Tauri 构建，不证明 Tier A、签名、TCC 或断电一致性。

## 两层隔离与负例

- `.app` 的 `CFBundleExecutable` 是 `launcher72`，不直接指向后端。它执行 `fail_closed_launcher.py`：必需本轮 marker、校验 app／supervisor hash、固定 HOME 和合成模型来源、清空调用者环境，拒绝覆盖参数与链接逃逸。
- 后端本身包含 `native72_guard.rs`，直接运行它也必须让 Tauri 实际解析出的 data/cache 同时命中固定 allowlist。默认区在任何 stat／canonicalize／读取前即被词法拒绝；允许路径内的链接仍拒绝。没有 marker、错误 marker 或任一路径越界均不会进入 `Host::launch`。
- `launcher-negative-tests.txt`、`launcher-negative-tests-2.txt`：4 个无 GUI 负例／正对照通过。`test-shell-guard-tests.txt`、`test-shell-guard-tests-2.txt`：3 个 Rust 用例覆盖实际 data/cache 双路径、错／缺 marker、data/cache 链接逃逸；默认区字符串只用于拒绝测试，没有读取。
- `control.py launch 3` 以 **env={}** 执行 bundle 的唯一入口。`app-3.log` 首行在 `Host::launch` 前给出 Tauri 解析的隔离 data/cache；`03-noenv-entry.ax.txt/png` 显示隔离 Workspace、合成开发来源与未配置的持久模型设置。后续重开 4／5／6 也均从该无环境入口启动。
- 收尾正常退出后将 marker 设为 disabled。`no-env-disabled-marker.json` 证明同一 bundle 入口在空环境下退出 64、拒绝于 app exec 前。以后不得直接启用它；重做须新建隔离对象与重新固定来源。

## 实际观察顺序

1. 经票 50 的产品 Workspace 打开种子登记隔离项目。原生 UI 发现并登记既有 Homebrew Node/npm；没有安装宿主工具或修改系统配置。`test-shell-seed.txt` 与 `03-*`。
2. 原生发送 `Check durio-fake:outside-slow`。只为隔离 BASE 中合成资源批准并保存规则，命令写出 PID 后循环。`before-crash-3.json` 同时核对持久 ToolCall 的组长／启动时刻／交出时刻和命令写出的 PID，并保存含旧有效规则的合成 SQLite 快照（非产品恢复操作）。`04-*`。
3. 逐 PID 复核自身应用 executable、启动时刻与 hash 后，对 app PID 99102 发 SIGKILL（`kill-3.json`，`exit-3.json` 为 -9）；未杀监督器或命令。以同一隔离区重开 PID 1693：`05-*` 显示异常退出、quick_check 通过、原 Run 按重启结束、ToolCall 结果未知、进程组已无运行成员、批次记录结果后释放归属；没有自动重放。
4. 在 UI 删除当前规则，规则版本变 v2；创建 `/bin/sleep 120` 用户终端。`06-*`。再次只强杀自身 app PID 1693（`kill-4.json`），重开 PID 59198。`07-*` 显示当前规则仍为空，旧终端实例结果未知，没有自动重启。
5. 旧有效规则快照仍在，发送 `Check durio-fake:outside-write`：`08-*` 显示仍需审批、未交给监督器、命令未启动；合成外部文件 `written.log` 不存在，原工作目录执行计数仍为一次。`after-reopen-4-before-crash-5.json` 对照旧快照 `removed_at=null` 与实时库较新的删除时刻，快照 hash 与保存时相同。
6. 在待审批时第三次只强杀自身 app PID 59198（`kill-5.json`），重开 PID 6893。`09-*`、`10-*` 显示该 Run 结束、旧审批失效、未交出命令显示未执行，无批准入口。
7. 选中该 Task，明确发送 `Check durio-fake:reply-only`。`11-*` 显示第二轮新 Run 完成；`native-final-readback.json` 证明新旧 Run ID 不同、Task ID 相同，原 Run 仍失败；原命令没有重放。
8. 正常 ⌘Q 退出，不再调用会自动启动应用的 UI API。假上游通过其 tty EOF 退出，GUI 锁释放。`post-native-known-processes.json` 核对本轮已知进程 PID 全部不存在；未清理不明孤儿，未动 `durio-probe.sh`。

原生工具：`mcp__cua_repl`（AX／截图／输入）；实验进程由 `functions.exec`／`control.py` 受控启动和按 PID 强杀。AX 全文与 PNG 并存，判断依据不只取截图。`fake-upstream-requests.json` 为恰好 3 个合成请求的非秘密摘要。`native-old-authorized.db` 与 `native-final.db` 只来自受控 native72 数据区；`isolated-artifact-manifest.json` 保留字节数／hash 并确认日志与库不含合成凭证值，未复制真实默认库。

## 失败、局限与继续条件

- 裸 executable 无法被 `mcp__computer_use` 识别；初次 bundle 缺监督器；其后发生严重的无环境自动重开偏差，均保留在 `attempt-1-tool-limit.txt`、`app-2.log`、`incident.md` 中。只有双层保护后的第 3–6 次启动计入本节观察。
- 两个只读观察 SQL 使用了过时列名，首次错误与修正时间边界分别记在 `invalid-query-before-crash-4.txt` 和 `invalid-final-readback-query.txt`；没有将后续回读冒充强杀前观察。
- 观察壳正常启动与产品候选只差前置路径守卫／专属身份，但仍有这项构建差异；不能将其说成未加守卫候选或 Tier A 的原生验收。真实 Tier A 验收交后续票 74／76。
- P1 没有从备份恢复入口。这里证明正常重开不会自动把旧快照回写，且当前失效事实在派发点有效；不扩展到票 19 Q12 的完整备份恢复／追加账本。
- 身份不明遗留进程的解除入口仍待用户裁定，没有实现或预选。票 72 保持 open。
