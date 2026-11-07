# 69 / 70 修复交接

## 精确对象

- 工作树 `/Users/nineofour/.codex/worktrees/durio-p1-repair70-credential-purpose/Durio-desktop`，分支 `codex/p1-repair70-credential-purpose`。
- HEAD `dc1c5ec721864aa20ad4f5ea53d4cb59f3a1ede9`，tree `9bd62ac8aca8a1e3ac86e168d51d5a9ac2853973`。当前 12 个 Rust 源／测试路径已暂存，WIP index tree `35773863e8204dc4bbb2b4516bd92852c6b84643`，工作区与暂存区产品内容相同。未提交。
- 固定需求来自 `/private/tmp/durio-p1-final-spec-20261108-QcbWpP/SPEC.md` 第 2 项、`/private/tmp/durio-p1-final-standards-20261108-d4IeFjad` 第 2 项。沿用票 15、19、69、70 与 `implement-spec`、`ub-mode`、`tdd`。

## 已完成

- 真实 RED 在 `01-red/receipt.json`、`stdout.txt`、`stderr.txt`，精确夹具 `red-test-only.patch` 与 `red-binding.json`。5 个用例按预期失败。A 实际收到 B 的 Bearer，返回 200。SQLite 写失败后 A 收到请求，重开显示旧配置 Ready。两种设置泄露及旧格式无凭证跨用途均命中。
- 新保存将规范化 base URL、固定 Responses/Bearer 与秘密一起写入原 Keychain service/account，数据仅保存在该凭证项。旧格式纯 token 仍可沿同一引用最近持久端点选用。无新值的跨用途保存要求重新输入适用凭证或换引用。跨用途 partial 后旧配置拒绝，新目的显式提交后可恢复。普通同用途轮换和已经派发的 Attempt 延续原语义。设置与发送共享同名锁，设置提交期锁定宿主累计的已知秘密。P0 环境接缝按当前端点在发送判定再验。M1–40、服务身份和 IPC 不变。
- `cargo fmt --all --check`、`git diff --check`、`git diff --cached --check` 通过。静态 `dryer --changed --threshold 0.8` 无候选。新树已有与锁文件等价的 Node/Codex 物理副本、pnpm 依赖和独立空 `target/`。
- RED 完成后共享 Rust 窗口已释放。没有本轮在途任务。协调者要求等待明确 followup 后再执行 Rust。

## 后续入口

1. 获协调者指定共享 Rust 窗口后，先核对 `git rev-parse HEAD HEAD^{tree}`、`git write-tree`、`git diff --exit-code`、可用空间。使用 `/private/tmp/durio-p1-repair70-purpose-20261108.jwi5Ma/run-hook.sh` 执行原生普通提交 hook，同次采 Rust coverage。该脚本产物不覆盖旧运行，失败时保留首次证据，再另建新阶段。避免按 phase 重复测试。若正式 hook 存非本任务 fixture 缺口，保留原始结果并报告协调者。
2. 同窗口内绑定实际构建。`bind-test.py ordinary-hook.stderr.txt hook-rustc.jsonl ordinary-hook-binding.json` 的参数均为该证据目录下的绝对路径。记录 `git rev-parse HEAD HEAD^{tree}`、输出通过/忽略计数、`export-coverage.sh`、受影响函数 CRAP 及未变既有高值范围。测试源码和 fixture 故障首证均不可覆写。
3. 再交 fresh merger。票 69/70 保持 open 等复审。仅合成本机 HTTPS、内存 CredentialStore 和临时数据区。真实 Keychain、真实 Provider、签名、TCC、默认数据及远端均不参与。本地旧纯 token 的既往跨用途半写无法推断，兼容逻辑只沿当前持久引用使用。旧运行二进制读取新带换行格式无法构造合法 Bearer，适用新实现。
