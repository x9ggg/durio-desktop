# 70 修复：认证用途与实际请求目标同一解析（2026-11-09）

工作树 `durio-p1-repair70-url-target`，分支 `codex/p1-repair70-url-target`，基线 INT `e52036b9`（含 69 受理修复）。第一次普通 hook 在共享 target 下因他树产物失败（原件保留在 `hook-1-shared-target/`）。协调者随后决定改用本树独立 target 运行普通 hook，并设 `CARGO_INCREMENTAL=0`，hook 通过后提交，结果见 `hook-2-local-target/`。

## 缺陷与错误前提

错误前提：「把原始 base URL 去掉末尾 `/` 后解析得到的地址，等于把原始串拼上请求路径后解析得到的目标前缀」。WHATWG 解析会把 `\` 视为 `/`、去掉制表符、消解 `.`／`..`／`%2e` 段、规范主机大小写，所以用途相同的写法可以发往同源不同路由。比如 `https://h` 与 `https://h\` 的用途相同，实际却分别发往 `/responses` 和 `//responses`。

## 修复

`model_service::endpoint` 只解析一次 base URL，并去掉路径末尾的斜杠。`credential_purpose` 与新增的 `request_target` 都由它得出，中继 `forward` 改用 `request_target`。用途串相同，请求目标串就相同，所以用途相同必然发往同一目标。

- 普通地址的用途串不变，例如 `https://h/`、`https://h/v1` 及其末尾斜杠写法。钥匙串记录格式仍为 `durio-model-credential-v1`，没有新增迁移，M1–40 保持不变。
- 仅对解析器视为等价的非常规写法，用途或目标会变化：反斜杠、点段、`%2e`、路径中的制表符、末尾多斜杠。

## 验证

用例 `relay::tests::send_boundary::an_old_run_receives_a_rotated_credential_only_when_both_addresses_reach_the_same_route` 使用真实 HTTPS 假上游、内存 CredentialStore 和隔离 SQLite。共 12 组「旧 Run 地址 → 后保存地址」，结论如下：

- 同一路由的 8 组照常轮换，且旧 Run 实际路由等于新 Run 实际路由：反斜杠根、末尾 `/`、`/.`、`%2e`、`x/..`、多斜杠加反斜杠、制表符、主机大小写。
- 同源不同路由的 4 组拒发（503），旧路由无请求：`/v2`、`/V1`、`/%761`、`/v1/v1`。

| 目录（`.scratch/checks/repair70-url-target/`） | 判定 | 说明 |
| --- | --- | --- |
| `01-red` | TEST_FAILED，**INVALID** | 缺钉住 Node sidecar，执行 `pnpm sidecars:fetch` 后重跑（哈希核验通过） |
| `02-red` | TEST_FAILED，**INVALID** | 假上游 `new URL('//responses')` 无路由，前置断言先失败 |
| `03-red` | TEST_FAILED，有效 | 首版断言：4 组泄漏到不同路由，`/v1/x/..` 同路由却被拒 |
| `04-green` | PASS 86/0 | 首版用例加修复 |
| `05-red` | TEST_FAILED，有效 | 用例改为整表比较（降 CC）后，在未修复代码上重取 RED，失败的 5 组与 03 相同 |
| `06-green` | PASS 86/0 | 共享 target |
| `07-red-isolated`／`08-green-isolated` | TEST_FAILED／PASS 86/0 | **本树独立 target** 重跑；理由见「共享 target 污染」 |
| `quality/manual-mutant-{1,2}[-isolated]` | 均 TEST_FAILED（被杀） | M1：`endpoint` 不去路径末尾斜杠；M2：`request_target` 不去序列化末尾斜杠 |

GREEN 范围是 `relay::`、`model_service::`、`model_settings::`、`run_manager::tests::model_policy::`。既有的用途、轮换、已登记收尾和真实 Pi 冻结用例均通过。`impl.patch` 是实现差异，`isolated.sh`／`isolated.log` 是独立 target 重跑脚本与输出。

## 普通 hook

`hook-2-local-target/` 使用本树 target 并设 `CARGO_INCREMENTAL=0`，在暂存 tree `086dd29e` 上运行 `pnpm check`，结果 PASS（exit 0），产生提交 `9c1996fa`。

- Rust：1090 通过、0 失败、26 ignored，其中桌面 958／0／22。
- Node：Desktop 419／0，Gateway 48／0，脚本夹具 136／0。

`hook-1-shared-target/` 是第一次在共享 target 上的失败原件，按原样保留。

## 质量

- **CRAP**（`quality/crapper-complexity.txt`，复杂度模式，未重建 llvm-cov）：`endpoint` CC2，`credential_purpose`／`request_target` CC1，新用例 CC4，`admit` CC1。按 0% 覆盖保守计算，上界分别为 6、2、20、2；新用例全程执行，实测应等于其 CC 4。`forward` CC 仍为 6，前次实测 CRAP 6.0。
- **Dryer**：`--changed --threshold 0.8` 无候选。
- **Mutator**：工具在改动行无变异位点（`quality/mutator-scan-*.txt`），因此补了两个手工变异，均被杀死。

## 共享 target 污染（须协调者知悉）

共享 `mutator-target` 的 dep-info 按工作区相对路径记录，fingerprint 按 mtime 判新旧。他树（53 树未提交改动 `crates/protocol/src/app.rs`）构建之后，本树更早 checkout 的同名 crate 被判为 fresh，于是复用了他树的产物。

- 第一次普通 hook（`hook-1-shared-target/`）在 `protocol:check` 失败：共享 `gen-ts` 与本树不一致。改用本树 target 运行时一致（exit 0）。
- 因此 03–06 链接的依赖 crate 可能来自他树，只作辅助证据。主证据是 07、08 和 `manual-mutant-*-isolated`。
- 其他树的共享 target 证据同样受此影响。

## 未决

1. **v1 记录**：修复前、带非常规地址写入的 v1 记录或旧纯 token（如 `https://h\`，当时实发 `//responses`），现在会随相同用途串发往 `/responses`。**协调者决定：不做；用户可推翻。** 理由是真实 Keychain 从未使用，P1 尚未交付，不存在需要迁移的真实记录。备选做法是把记录标记升为 v2，让 v1 一律失效并要求重存。
2. **query／fragment**：地址带 query 或 fragment 时目标仍不合常理，例如 `#f` 会吞掉路径。这是既有行为，超出本票范围；用途串保留它们，保守拒发不变，这里只作记录。
3. **共享 target 污染**：见上一节，影响其他组在共享 target 上的证据，由协调者处理。

没有推送、写 GitHub，也没有触碰真实 Keychain、Provider、TCC 或其他 worktree。
