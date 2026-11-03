# 55：在授权范围内隔离执行命令

ID: 55
Type: task
Status: ready-for-agent
State: open
Assignee: Claude Code 本地会话（2026-11-03 起由 P1 剩余票协调者派发 implementer 子 agent；分支 codex/p1-55-authorized-seatbelt-command，自集成分支 codex/p1-remaining 认领提交起）
Blocked by: 53, 54
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-03（认领，开始实施）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 真实命令经监督器和 Seatbelt 执行，使用受构造环境；隔离自检失败时禁止新 Run。

**Blocked by:** [53：建立写入前基线与 Change Batch](53-change-batch-baseline.md)、[54：登记项目工具链](54-register-toolchain.md)。

## Acceptance criteria

- [ ] 用户在明确 Workspace 和已登记资源内发起命令，宿主形成当前 Run 的有效授权与 profile，经不持凭证的监督器执行，并显示真实输出、退出／信号及执行身份。
- [ ] 文件 deny-default：仅当前授权的 Workspace／执行侧数据可写，登记工具链只读执行；应用数据、凭证库、控制 socket、未授权 HOME 与当前禁区被拒绝，阳性对照仍可用。
- [ ] 构造 PATH、替代 HOME、TMPDIR／XDG 及必要资源，不继承用户 rc、完整 HOME、模型秘密或控制 token；本机 loopback／控制 socket 按既定限制，公网与内网不恢复旧受控出口政策。
- [ ] 执行前确认写入基线与授权仍有效，必要记录失败不交出新动作；启动失败或边界不可用时不回落无隔离路径。
- [ ] 启动执行一次阳性／阴性隔离自检，失败保留浏览、编辑和诊断，拒绝新 Run；真实产品路径覆盖禁区／loopback 拒绝、范围内命令及安装所需资源。
- [ ] 本票只开启已满足默认授权的命令；尚未具备的越界批准、PTY 与后台作业保持明确不可用。

## Scope and verification

隔离沿用现行 Seatbelt 单层路线；不恢复执行卷、VM、别名／inode 检测或受控出口。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 8](08-security-boundaries.md)、[票 25](25-isolation-route.md)、[票 10](10-execution-lifecycle.md)、[票 9](09-file-git-recovery.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：票 54 交接（协调者登记）：执行依据经 `Toolchain::view()?.execution` 取得，`None` 时不得执行、原因见各 `tools[i].check`；本票须接入「工具链不可用时拒绝新 Run」（当前 P0 Run 仍走系统 PATH），并在 Seatbelt 内实测登记工具、trustd／FSEvents 例外与 pnpm 锁目录。详见[票 54 Delivery record](54-register-toolchain.md#并行与集成提示)。
- 2026-11-03：认领实施，本票分支 `codex/p1-55-authorized-seatbelt-command`。前置 54 已关闭；53 的代码已整合（集成 `47d8c59f`），但仍缺批次卡片的原生观察而保持 open——本票据已整合的 53 接口实施，**在 53 关闭前本票不得关闭**。未推送、未写 GitHub。
