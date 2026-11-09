# K1 结果：票 69 合成 Keychain A／B（2026-11-09）

结论：**A 通过，B 通过**。全程没有出现任何系统提示或授权对话框。两个合成条目都已删除，并回验为「明确不存在」（退出码 44，stderr 为规定文本）。默认 App 数据区没有被打开，只用 `stat` 读了元数据，前后结果一致。69 受理用例的当前补证为 3/3 GREEN。

计划与适用性核对见 [PLAN.md](PLAN.md)，固定对象见 [pinned-identities.txt](pinned-identities.txt)。授权原话：「授权 K1，开始合成 Keychain A/B 测试」，只覆盖 K1。

## 身份

- 执行基线是 `555cabe058b89cc0cc402614998c77d14aa66441`。A 执行时 HEAD 为 `0f1a7fd3`，它是在基线上新增的 docs 提交，只加入计划与固定对象。`git diff 555cabe0 0f1a7fd3 -- . ':!.scratch'` 输出为空，产品字节相同。
- 测试二进制为 `target/debug/deps/keychain-ac01ad6165f82cab`，SHA-256 `2ed93d2f…5613`，CDHash `c461e0c7…7010`，签名为 adhoc。
- 宿主为 `target/debug/durio-desktop`，SHA-256 `63b80fbd…0415`，CDHash `3c664068…fbee`，签名为 adhoc。seed 之后、第二次启动之前各复核了一次，哈希都没有变。
- 本树 `./target` 经 heavy.lock 构建，`CARGO_INCREMENTAL=0`，`CARGO_BUILD_JOBS=2`。sidecars 从 `native-artifacts/dnf1109/src/apps/desktop/sidecars` 用 APFS 克隆取得（含 codex），`fetch-sidecars --verify-only` 通过。

## A：接缝探测（`runs/A-20261109T064005Z/`）

命令（在 worktree 根目录执行，参数中没有秘密）：

```
DURIO_KEYCHAIN_PROBE=authorized scripts/keychain-acceptance/run-seam-probe.sh \
  .scratch/durio-macos-v1/deliveries/k1-keychain-ab-2026-11-09/runs/A-20261109T064005Z \
  target/debug/deps/keychain-ac01ad6165f82cab 2ed93d2fe4059d0d90de4f43730d249a2729c1528695ee38b77925f833225613
```

| 步 | 结果 | 证据 |
| --- | --- | --- |
| 哈希核对 | sha256 与 expected 一致 | `identity.txt` |
| 前置：原本不存在 | 退出码 44，stderr 恰为未找到，stdout 为空 → PASS | `precheck.*` |
| 读取得 Missing → 创建 → 独立确认 → 读取 → 覆盖 → 读取 → 删除 → 读取得 Missing | 测试退出码 0，`1 passed`，依次输出 `CREATED`、`DELETED`，stderr 为空 → PASS | `probe.*` |
| 回验不存在 | 退出码 44，stderr 恰为未找到 → PASS | `postcheck.*`、`cleanup.txt`（confirmed-missing） |
| 脱敏 | 输出中没有合成值 → PASS | `redaction.txt` |

脚本退出码为 0。整段测试耗时 0.10 s，没有任何对话框。

## B：产品路径（`runs/B-20261109T064014Z/`）

| 步 | 命令／操作 | 退出码／结果 |
| --- | --- | --- |
| 1 核对 | 核对 HEAD、计划、脚本、宿主与 supervisor 的哈希及宿主 CDHash；确认 `DURIO_MODEL_*` 为 0、BASE 不存在、47069 无监听；对默认区做 `stat` | 全部一致（`step1-identity.txt`、`default-area-before.txt`） |
| 2 precheck | `DURIO_KEYCHAIN_PROBE=authorized scripts/keychain-acceptance/product-item.sh precheck $RUN/keychain` | 脚本 0；security 44，stderr 为规定文本；`precheck-missing`=`20261109064014` |
| 3 seed | `lockf heavy.lock desktop-check.sh seed /private/tmp/durio-k1-b /private/tmp/durio-k1-b/project`（脚本取自 `git show HEAD:…/50-edit-and-save/scripts/desktop-check.sh`，SHA-256 见 `desktop-check.sha256.txt`） | 0，`SEEDED`；之后宿主哈希不变 |
| 4 假上游 | `tail -f /dev/null \| DURIO_FAKE_UPSTREAM_KEY=<合成值> DURIO_FAKE_UPSTREAM_PORT=47069 node scripts/fake-upstream/serve.mjs` | 就绪行 `{"port":47069}`；只监听 `127.0.0.1:47069` |
| 5 保存 | `desktop-check.sh launch`；用 cmux-cua 填写地址、model ID、引用名和合成凭证，再保存 | 「已保存设置修订 1」；凭证「可用」（`shots/05-saved.png`）；数据区为 `/tmp/durio-check-<pid>/home/…`，即隔离区 |
| 6 verify-created | `product-item.sh verify-created $RUN/keychain` | 脚本 0；条目位于登录钥匙串文件中；`cdat`=`20261109064216Z`，不早于 precheck；属性输出里没有值 |
| 7 重开 | ⌘Q 后经应用内退出确认，再次 launch | 修订 1 仍为实际选用，凭证「可用」（`shots/07-reopened.png`）。登记工具链后，Run 面板显示「可派发 … 凭证：登录钥匙串 durio-acceptance-69（设置修订 1）」（`shots/07b-run-panel.png`） |
| 8 闭环 | 发送 `Check durio-fake:echo-key-stream` | Run 已完成，输出 `echo Bearer [REDACTED]`；Trace 的「凭证来源」为「登录钥匙串 durio-acceptance-69（设置修订 1）」，上游为 `http://127.0.0.1:47069/v1`（`shots/08b-sent.png`、`08c-trace.png`）。假上游只收到 1 条请求：`/v1/responses`，`authOk: true`，`scenario: echo-key-stream`（`fake-upstream-requests.txt`，不含请求头） |
| 9 结束 | ⌘Q 后确认退出；对本轮 serve 进程的精确 PID 发 SIGTERM；用 TaskStop 停掉本轮的 tail 供给 | `launch-1/2.exit.txt` 均为 0；`fake-upstream exit=0`；47069 无监听；没有残留的 durio、supervisor 或 gateway 进程 |
| 10 归档 | `app-1.log`、`app-2.log` | — |
| 11 脱敏 | `grep -rlF <合成值> /private/tmp/durio-k1-b $RUN` | grep 退出码 1，无输出 |
| 12 删除 | `product-item.sh delete $RUN/keychain` | 脚本 0；delete 返回 0（stderr `password has been deleted.`，stdout 只有属性、不含值）；postcheck 44，stderr 为规定文本；`cleanup-confirmed` |
| 13 清理 | `rm -rf /private/tmp/durio-k1-b`；再次对默认区做 `stat` | BASE 不存在；`default-area-after.txt` 与执行前相同 |

最终回验（`final-recheck.txt`）：对两对 service＋account 各精确执行一次 `security find-generic-password`，均为 44 加规定 stderr。

## 出现过的提示

- **系统提示或授权对话框：无**。每次关键操作后都用 `list_windows on_screen_only` 检查，没有 SecurityAgent 等系统窗口。
- **应用内页面对话框（不是系统提示）**：两次 ⌘Q 都弹出 durio 自己的「退出 durio · 确认退出并停止活动」网页模态框。这是产品的退出协调界面，执行时确认了退出。计划第 2 节没有预先列出这一项，在此如实记录；它不属于钥匙串、TCC 或系统授权类提示。

## 相对计划的偏差

1. **第 7 步多了「登记项目工具链」**。11-04 之后，产品要求先登记项目工具链才能派发 Run。重开后 Run 面板显示「不可派发 Run：项目工具链未登记」。执行时在产品界面点了「发现工具链」，勾选 Homebrew 的 Node 和 pnpm 后点「确认登记所选」。登记记录写入隔离数据区，COREPACK_HOME 也在隔离 cache 下。这一步不涉及凭证、签名、TCC 或默认数据区，也没有出现系统提示。
2. **cmux-cua 输入时首字母丢失**。在网页输入框里，「点击聚焦后立刻 foreground 键入」会丢掉第一个字符：地址框得到 `ttp://…`，model ID 框得到 `ake-model`。保存前已用 ⌘A 全选重输并截图核对（`shots/04-filled.png`）。凭证框显示 29 个圆点，与合成值长度相符；假上游返回的 `authOk: true` 也证明凭证完整。没有以错误的值保存过。

## 69 产品修复 5bdf4c00 的当前补证

- 证据目录 `.scratch/checks/k1-keychain-ab/02-69-admission-green-current/`，verdict 为 PASS，3/3 通过：
  - `model_settings::tests::a_refused_credential_does_not_block_a_later_valid_save`（拒绝后重试污染）
  - `model_settings::tests::a_failed_keychain_write_saves_nothing`（拒写后普通字段污染）
  - `model_settings::tests::overlapping_saves_protect_pending_inputs_and_keep_independently_observed_credentials`（在途输入污染）
- 这是在当前候选上对已缺失原件做的补证，不是原件。代码已修，没有制造 RED。原件（RED、最终 hook、覆盖、seed binding）缺失的事实不变。

## 其他检查

- `.scratch/checks/k1-keychain-ab/01-keychain-acceptance-fixtures/`：keychain-acceptance 与 serve 的合成用例 66/66 PASS。脚本没有改动。

## 证明范围与剩余缺口

- 已证明：c1d5e72d 之后的新条目格式（用途记录＋秘密）在真实登录钥匙串上走产品路径，覆盖保存、跨重启读回、发送边界读取、本机假上游闭环、脱敏和删除。接缝层的新建、覆盖、读回和 Missing 归类也在当前候选上重新取证。
- 未证明：
  - 宿主是 debug 构建，签名为 linker-signed adhoc，不证明 Tier A 稳定签名下的 ACL 和重建前后不重弹，这部分属 K2／74／R3。
  - 真实凭证（R2）与真实模型（R1）未涉及。
  - 拒绝、解锁诊断不在本轮范围。
