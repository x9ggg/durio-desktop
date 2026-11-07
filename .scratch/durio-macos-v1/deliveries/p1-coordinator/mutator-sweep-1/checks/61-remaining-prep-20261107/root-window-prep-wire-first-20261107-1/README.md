# 61 wire-first：未授权 root lease 模板

本目录只新增静态交接元数据。专属工作树为 `/Users/nineofour/.codex/worktrees/durio-p1-61-remaining-prep/Durio-desktop`，本次核对 HEAD 为 `f8eeb577abde43994b8e2d42521a35025f3aabd7`。没有改源、旧绑定或旧归档，没有访问 fixture、target、runtime 闭包或共享编译缓存，没有 seal、activation 或运行检查。

原字节模板为 [root-authorization.wire-first.unauthorized.template.json](root-authorization.wire-first.unauthorized.template.json)。它沿用 controller-2 的 15 个字段，并填入当前归档的 wire-first 固定 scope；`runtime_authorized=false`、`exclusive_target_window=false`，动态窗口与 `worker_head` 保持 `null`。该文件不是执行授权，不写入运行目录。

## 精确字段

实际授权原件保留以下全部 15 个字段。当前模板中的 source/runtime/tool/environment/scope SHA 只是现有静态绑定；唯一窗口内 fresh 核验若改变 compiler/tool、environment 或其他语义身份，须先形成新的对应固定 scope 与绑定，再由 root 对其原字节授权。不能把旧 SHA 填进新执行身份，也不能修改旧 plan/receipt 强行复用。

| 字段 | 实际授权必须绑定的值 |
| --- | --- |
| `runtime_authorized` | boolean；本模板为 `false`，仅 root 明确放行后实际原件可为 `true` |
| `exclusive_target_window` | boolean；本模板为 `false`，仅 root 交出唯一 Rust/target 窗口后实际原件可为 `true` |
| `synthetic_tls_scope_resolved` | boolean `true`；仅合成 HTTPS 临时证书、客户端信任，不写 Keychain 或系统信任 |
| `source_pin` | 完整产品提交 `01b4ce0d593543a70d7c121e54b92dca05ebcc98` |
| `source_manifest_sha256` | 当前实际 source manifest 原字节的 64 位 SHA-256，与 fixed scope/binding 完全相同 |
| `runtime_manifest_sha256` | 已冻结私有闭包 fresh 核验后 runtime manifest 原字节的 64 位 SHA-256，与 fixed scope/binding 完全相同 |
| `tool_manifest_sha256` | 包含实际 Cargo/rustc 身份的 tool manifest 原字节的 64 位 SHA-256，与 fixed scope/binding 完全相同 |
| `environment_sha256` | 当前实际 environment manifest 原字节的 64 位 SHA-256，与 fixed scope/binding 完全相同 |
| `semantic_scope_sha256` | 当前 `scopes/wire-first.json` 原字节的 64 位 SHA-256；本模板静态值为 `6606ffc4535975907dd5e9e84cf3d88680177c8c5a244b19b3a8fdda861c7a59` |
| `worker_head` | 实际 receipt 所属工作树完整 40 位 HEAD，须与激活 binding 及真实 Git 身份一致；本模板留空，不能把本次静态核对 HEAD 当成已 seal |
| `authorized_fqns` | 单元素字符串数组，精确为模板中的 wire-first FQN |
| `authorized_variants` | 字符串数组 `['baseline', 'rm52', 'rm54']`，与本组固定 scope 完全一致；不是立即派发全部变体的指令 |
| `window_id` | root 当次唯一窗口的非空标识；本模板为 `null` |
| `issued_at_utc` | root 当次实际签发时间，UTC 时间字符串；本模板为 `null` |
| `expires_at_utc` | root 当次实际失效时间，UTC 时间字符串；运行须在有效窗口内正常完成；本模板为 `null` |

## 未来保存路径

以下仅为已有 controller-2 指定的目标路径，本轮未创建或访问：

- root 实际授权原件：`/Users/nineofour/.codex/worktrees/durio-p1-61-remaining-prep/Durio-desktop/target/mutation-workers/61-extension-01b4ce0d-1/.measurement-61-v2/root-authorization.json`
- baseline 原字节快照：`/Users/nineofour/.codex/worktrees/durio-p1-61-remaining-prep/Durio-desktop/.scratch/durio-macos-v1/deliveries/p1-coordinator/mutator-sweep-1/checks/61-remaining-prep-20261107/bound-extension-01b4ce0d-controller-2/execution-root-1/wire-first/baseline-1/root-authorization.json`
- rm52 原字节快照：同组 `rm52-1/root-authorization.json`
- rm54 原字节快照：同组 `rm54-1/root-authorization.json`

每次输出须保存当次授权的完整原字节，并将 raw SHA、规范化 semantic SHA、固定 scope SHA 绑定到原始 `source_bound`。执行后复核实际原件与快照均未漂移；独立 audit 回读原始 stdout、SHA 与正常完成事实。

## root 调度顺序

当前窗口仍属 73，随后 55 coverage 优先。61 等 root 明确交出唯一窗口后，先完成允许的 fresh 核验、source-only seal 与 activation，再只运行 `plans/wire-first/baseline.json`。baseline 的业务 PASS、实际 binary/artifact 与正常资源审计均被接受后，root 再另行放行 rm52、rm54；完整 scope 提前包含两个位点不能替代该次放行。

同组仅使用一份完整适用性身份一致的有效 PASS baseline；两个单点各自恢复精确字节和 mode。按 controller-2 `group-plan.json` 逐组闭合，不因切换单点重复 baseline。只有 `window_id`、`issued_at_utc`、`expires_at_utc` 变化不机械废弃仍适用 PASS；source/env/runtime/tool/receipt HEAD/FQN/variants/scope 变化按实质影响重验。原十九行、FAIL、INVALID、retired 均保留。

## 本次动作记录

1. 回读专属工作树 HEAD/status、controller-2 的模板和 wire-first scope，仅核对静态元数据。
2. 新增未授权模板及本说明；未改旧 source/binding/plan/receipt。
3. 仅做 JSON 字段、固定 scope 和原字节 SHA 的静态核对及 Git 差异检查；本轮无运行测量或新 K/S/compile INVALID。
