# 69／70 凭证用途与设置提交修复

旧 Run 的中继冻结地址、凭证引用和稳定服务 ID。命名凭证的新格式在原 Keychain service/account 的一个值中保存规范化 Base URL、Responses/Bearer 及秘密。设置改到另一用途后，旧 Run 的首发和重试均在 Attempt 登记前核对；已登记 Attempt 按当时的材料和版本收尾。仅写凭证、设置事务失败时，重开后旧配置仍拒绝，显式保存匹配新用途的配置可恢复。

同名锁覆盖设置核对、Keychain 更新及 SQLite 提交。宿主同一份已知秘密集合用于设置、派发和诊断，设置入口对新值、当前旧值与此前解析过的值做保守拒绝。最终提交时再次核对集合。旧格式单个 token 仍可沿同名最近持久地址使用。等价 URL 和同用途轮换保持原行为，改到另一用途需录入适用凭证或选用另一引用。

服务身份、M1–40、IPC 和 Provider 协议不需要迁移。纯 token 缺少可核实的用途元数据，无法追溯修复前发生过的部分写入，也无法识别账户或服务端授权范围变化。新格式带换行的 Keychain 值只能由支持该格式的宿主使用。P0 环境接缝用所选来源此刻的端点再验，进程环境外的改动需要重启才能看到。

## 固定来源与核验

- 交付分支 `codex/p1-repair70-credential-purpose`，工作树 `/Users/nineofour/.codex/worktrees/durio-p1-repair70-credential-purpose/Durio-desktop`。产品 `c1d5e72dc4866004564d4f6d440acc72ffa1acfd`，tree `745a80d0c41961f62b3aa79c276ccdd3b296c850`，直接父 `639afe5b07e31dddffb5687cd3f69973a3952ee6`。工作树干净。
- 51 最终源码已先合入本工作树。51 的 13 个独有产品路径逐字节相同，70 的 11 个独有路径与原暂存一致。重叠的 `run_manager.rs` 两方 hunk 分开。INT `6d8f9a1adbe089bcd8b172245ecfce961f8cce38` 相对本次直接父只有 `.scratch/` 差异。见 `replay-verification.txt` 与 `final-source.txt`。
- 修复前 `01-red/receipt.json` 有五个真实失败。第一个本机 HTTPS 端点实收为第二个端点保存的 Bearer。SQLite 插入失败后旧 Run 仍返回 200 且 A 实收一次，重开显示旧配置可派发。两条明文设置路径和纯 token 无新值跨用途也命中。RED 的源码补丁与实际二进制／extern 身份另存 `red-test-only.patch`、`red-binding.json`。
- 普通提交 hook `pnpm check` 通过。Rust 1081 通过、26 忽略，桌面 Rust 949 通过、22 忽略。前端 418、Gateway 48、脚本夹具 135 全通过。五个 RED 对应 GREEN 由同次 hook 取得。真实 Pi 的地址／模型冻结、原用途凭证轮换、已派发收尾、同用途设置写失败，以及 51 另存目标和写前基线用例同次通过。见 `ordinary-hook.stderr.txt`、`ordinary-hook-summary.json`、`affected-green.txt`。
- `ordinary-hook-binding.json` 记录桌面测试二进制 SHA-256 `33df3591cf19f5e03ae7b1f01a2c57da7878b76807f986bea2096294732cde63`、platform extern `a73b992d608ad27627901a272b8f588cc447eee8f8b5317af692bee0e5d742de`、protocol extern `577e7e8ea675c0005bc407d9910fa0193c0a720fa263949f6569beeddb9c62c7`。私有副本、LLVM profile、V8 profile 索引均来自这一轮。
- 同轮覆盖率导出成功。`persist`、`with_current`、`decide` 的 CRAP 分别是 8.0、6.0、7.0。`Host::start_in_account` 既有 CC 12，本轮只接入共享脱敏集合，CRAP 12.0。Dryer 0.8 无候选。未增加全库变异检查或重跑既有 RED。

69／70 保持 open，等待受影响的独立 Spec／Standards 复审。检查使用本机假上游、测试客户端专用临时 CA、内存 CredentialStore 和隔离数据区。真实 Keychain、Provider、签名、TCC 与默认数据未执行，尚无本轮原生验收。
