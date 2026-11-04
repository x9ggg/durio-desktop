# 票 69 交付材料：持久配置模型服务与 Keychain 凭证

责任票：[69-model-settings-keychain](../../issues/69-model-settings-keychain.md)。本目录只放本票的证据与观察原件；结论与逐项验收见责任票的 Delivery record。

## 目录

| 路径 | 内容 |
| --- | --- |
| `plans/` | `pnpm check:evidence` 的计划（RED／GREEN、手工变异与比较） |
| `checks/red-platform-keychain`、`green-platform-keychain` | ④ 接缝 OSStatus 归类：桩（一律 Failed）下 3 项断言失败 → 实现后通过 |
| `checks/red-settings`、`green-settings` | 核心库设置修订、启动选用（开发接缝／设置／失败不回落）、设置保存与校验共 23 项：`todo!` 桩下全部失败 → 实现后通过 |
| `checks/red-launch`、`green-launch` | 宿主入口选用已保存设置并经接缝读凭证、凭证被拒时阻止 Run；真实 Gateway＋假上游 e2e：凭证只到上游、Run 记下凭证来源。RED 为断言失败（启动仍按未配置接线、Binding 未记来源） |
| `checks/red-ts`、`green-ts` | 前端展示与读取／保存顺序 8 项：空桩下均为断言失败（替身先断言宿主被调用）→ 通过 |
| `checks/name-boundary-*` | 引用名长度边界：基线通过；第一次变异运行的环境说明与基线不同，比较 INVALID（保留）；同环境重跑 KILLED |
| `checks/pre-commit-*.txt` | 三个产品提交的 pre-commit（`pnpm check`）原始输出，均 PASS |
| `checks/crapper-*`、`dryer-*`、`mutator-*` | 质量工具原始输出（crapper／mutator 在隔离副本上运行，首行注明输入） |
| `screenshots/`、`desktop/` | 原生窗口观察与隔离数据区回读（不访问钥匙串） |
| `keychain-acceptance/` | **待授权**的真实钥匙串验收计划（`README.md`）与执行前固定对象原始输出（`pinned-identities.txt`）；两个辅助脚本已移到 `scripts/keychain-acceptance/` |
| `checks/red-login-target`、`green-login-target`、`-2` | 接缝查询只指向登录钥匙串文件：旧查询（无 search list／use keychain）下 3 项断言失败 → 通过 |
| `checks/red-keychain-scripts`、`green-keychain-scripts` | 辅助脚本在假 `security` 上的分支：旧脚本 42 项失败 → 45 项通过 |
| `checks/red-fake-port`、`green-fake-port`、`-2` | 假上游固定端口与占用即退出：2 项失败 → 通过 |
| `checks/*-kc*`、`checks/pre-commit-kc/` | 本轮 crapper／dryer／mutator 原始输出与手工变异核对；两次产品提交的 pre-commit 输出（含失败尝试）与 B 构建输出 |

## 原生窗口观察（2026-11-03）

构建：`pnpm --filter @durio/desktop build` 后 `cargo build -p durio-desktop -p durio-supervisor --features tauri/custom-protocol`（debug，未签名），代码与提交 `2808c9c9` 的产品文件一致。`HOME=/tmp/d69h`（指向会话 scratchpad 的短符号链接，结束后已删除）直接运行二进制；取 GUI 锁后由 cmux-cua 操作，完成后释放。两次运行都不经过任何钥匙串读写：没有已保存设置时不读凭证，校验失败发生在钥匙串写入之前，开发接缝启用时不读钥匙串。

| 截图 | 观察 |
| --- | --- |
| 69-01 | 新数据区（核心库 v12）：「模型服务 · 本次启动实际选用 · 未配置」「已保存的设置 · 未设置」，表单默认 OpenDesign／opendesign |
| 69-02 | 填写 `http://api.example.test/v1` 与合成凭证后保存：「没有保存：地址：只接受 https 地址；http 只用于本机回环地址」，凭证输入框为密码框 |
| 69-03 | Run 面板：「不可派发 Run：未配置模型服务：在「模型服务」中保存设置后重启 durio（开发时也可设置 DURIO_MODEL_*）」 |
| 69-04 | 以合成的 `DURIO_MODEL_*` 启动：「开发接缝 · 本次启动使用 DURIO_MODEL_* 环境变量：fake (t69 dev seam) · fake-model（凭证：环境变量 DURIO_T69_SYNTHETIC_KEY）」 |

`desktop/run1-core-db-readback.txt`：运行 1 退出后核心库 v12、`model_settings` 0 行、`run.credential_source` 列存在，合成凭证不在数据区任何文件中。`desktop/run2-secret-scan.txt`：开发接缝的合成凭证不在数据区与启动日志中。

键入合成文本时首字符偶有丢失（cmux-cua 首次键入聚焦），69-02 中 model ID 为 `odel-a`，不影响观察。保存成功、重启读回、凭证「可用／被拒绝」等需要钥匙串的界面状态由自动测试覆盖，原生观察列为待授权（见 `keychain-acceptance/README.md` B）。
