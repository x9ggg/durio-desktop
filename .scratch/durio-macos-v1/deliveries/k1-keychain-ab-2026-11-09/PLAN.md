# K1：票 69 合成 Keychain A／B 验收计划（2026-11-09）

授权：用户在聊天中明确授权 K1，原话「授权 K1，开始合成 Keychain A/B 测试」。授权只覆盖 K1（P76-PLAN §5 K1 行：登录钥匙串中唯一的合成 service＋account，核对原本不存在 → A 创建、读取 → B 读取 → 清理并回验）。不覆盖签名（R3）、真实凭证（R2）、真实模型（R1）、TCC、默认 App 数据区（R7）及其他动作。

候选：分支 `codex/p1-k1-keychain-ab`，执行基线 `555cabe05`（与最终产品 `d530c3b2` 非 `.scratch/` 字节一致）。原计划见 `deliveries/69-model-settings-keychain/keychain-acceptance/README.md`，本计划沿用其对象、判定、退出码与「本轮创建」标记规则，只改下文「相对原计划的调整」所列各点。

## 1. 适用性核对（执行前）

| 项 | 原计划依据 | 当前候选上的事实 | 结论 |
| --- | --- | --- | --- |
| 平台接缝 `crates/platform/src/keychain.rs` | 4f038a86：只经登录钥匙串文件读写 | 原 A 执行后只有 `54b2a734`：把「新建，重复则覆盖」与「打开登录钥匙串」抽成可注入函数并加单测；查询字典、FFI 调用与顺序不变 | A 的测试与判定仍适用；测试二进制须在当前候选上重建并重新固定 |
| A 测试 `crates/platform/tests/keychain.rs` | 原样 | 自原执行起未改 | 适用 |
| 条目格式（c1d5e72d 凭证用途记录） | 原 B 条目值为纯 token | 值改为 `durio-model-credential-v1\n<用途>\n<秘密>`，仍经同一接缝 `write(service, account, value)` 写入同一 service／account；`kSecAttr*` 属性不变 | `product-item.sh` 只查存在与 `cdat`、不读值，不受影响；A 写的是原始合成值，不经该格式 |
| 70 的 `Endpoint`（用途＝协议＋bearer＋规范化 URL） | 原 B 用 `http://127.0.0.1:47069/v1` | `model_settings.rs` 仍接受回环 http；用途由该地址规范化得出，存入条目值 | 适用；假上游地址不变 |
| `scripts/keychain-acceptance/product-item.sh` | 5fa5da57 | 之后只有 `94aba9ea` 新增 `DURIO_ACCEPTANCE_ACCOUNT`（只接受 69／70，默认 69） | 适用；本轮不设该变量 |
| `run-seam-probe.sh` | 原样 | 未改 | 适用 |
| 假上游 `scripts/fake-upstream/serve.mjs` | 就绪行 `{"port":47069}`；stdin EOF 退出 | 新增可选 TLS（未设证书时就绪行仍为 `{"port":47069}`）与 SIGTERM 退出；`echo-key-stream` 与 `/__fake/requests` 仍在 | 适用 |
| `desktop-check.sh`（50 交付） | seed／launch | 未改；debug 宿主从 `target/debug` 运行时走开发拓扑（`sidecars/node` 运行 Gateway 源码） | 适用 |
| 宿主数据区 | Tauri `app_data_dir`（随 `HOME`） | 未改；钥匙串仍按 passwd 主目录定位（预期行为） | 适用 |

合成测试：`pnpm test:fixtures` 中的 keychain-acceptance 与 serve 用例在当前候选上 66／66 通过（`.scratch/checks/k1-keychain-ab/01-keychain-acceptance-fixtures`）。**脚本与原计划无需修改**，因此本轮不改脚本、不新增用例。

## 2. 预期会出现、可以接受的系统提示

**无。** A、B 每一步预期都不出现任何系统对话框或提示，理由：

- A：条目由测试二进制经 SecItemAdd 新建，ACL 信任创建者；读、覆盖、删除都由同一二进制完成。`security find-generic-password` 不加 `-g`／`-w`，只读属性，不需要解密授权。
- B：条目由 debug 宿主新建，重开后由同一二进制（同一 CDHash）读取。`security delete-generic-password` 在 11-04 第三轮同类条目上未弹框。假上游只监听 127.0.0.1，项目目录与数据区在 `/private/tmp`，不涉及受保护目录。

因此，任何钥匙串解锁／「想要使用您的机密信息」／允许拒绝对话框、TCC 对话框、防火墙对话框或其他系统弹窗，一律算「预期外」，立即停止（见第 5 节）。

## 3. 固定对象

执行前生成 `pinned-identities.txt`：HEAD、本计划与两个脚本的 SHA-256、A 测试二进制与 B 宿主（及 supervisor）的路径、SHA-256、`codesign -dvvv` CDHash。之后每步前核对，不符即停。

## 4. 步骤

`security` 只对下列两对精确调用 `find-generic-password`／`delete-generic-password`（由脚本给出 `-s`、`-a` 与登录钥匙串路径），不加 `-g`／`-w`，不列举、不 dump、不读其他条目。证据中不得出现合成值；若出现值，只记其哈希。

### A（接缝探测）：service `app.durio.desktop.dev.keychain-probe-69`，account `durio-probe`

在 worktree 根目录：

```
DURIO_KEYCHAIN_PROBE=authorized scripts/keychain-acceptance/run-seam-probe.sh \
  .scratch/durio-macos-v1/deliveries/k1-keychain-ab-2026-11-09/runs/A-<UTC> <固定的测试二进制> <其 SHA-256>
```

脚本内顺序：核对哈希 → 前置查询（只有退出码 44 且 stderr 恰为未找到才算不存在）→ 测试二进制（读到 Missing → 新建 → 独立确认在登录钥匙串文件中 → 读回 → 覆盖 → 读回 → 删除 → 读到 Missing）→ 事后查询（须为同一「明确不存在」）→ 输出中无合成值。须退出 0。

### B（产品路径）：service `app.durio.desktop.dev.model-service`，account `durio-acceptance-69`

`RUN=.scratch/durio-macos-v1/deliveries/k1-keychain-ab-2026-11-09/runs/B-<UTC>`；隔离数据区 `BASE=/private/tmp/durio-k1-b`（执行前须不存在）。

1. 核对固定对象；`env | grep '^DURIO_MODEL_'` 无输出；默认 App 数据区相关路径只做 `stat`（不打开、不列举）记录存在性与 mtime：`~/Library/Application Support/app.durio.desktop.dev`、`~/Library/Caches/app.durio.desktop.dev`、`~/Library/Logs/app.durio.desktop.dev`。
2. `product-item.sh precheck "$RUN/keychain"`，须退出 0。
3. `desktop-check.sh seed "$BASE" "$BASE/project"`（经重型锁）；再核对宿主 SHA-256。
4. 假上游：`tail -f /dev/null | DURIO_FAKE_UPSTREAM_KEY=<合成值> DURIO_FAKE_UPSTREAM_PORT=47069 apps/desktop/sidecars/node/bin/node scripts/fake-upstream/serve.mjs`，stdout／stderr 存 `$RUN/fake-upstream.*`。就绪行须为 `{"port":47069}`；进程退出即停止，不换端口。（相对原计划：stdin 由 `tail -f /dev/null` 供给，结束时向本轮自己启动的 serve 进程的精确 PID 发 SIGTERM，替代 Ctrl-D。）
5. `desktop-check.sh launch "$BASE"`（后台）；cmux-cua 在「模型服务」填写地址 `http://127.0.0.1:47069/v1`、model ID `fake-model`、凭证引用名 `durio-acceptance-69`、凭证为合成值，保存。期望设置修订 1、凭证「可用」，截图。
6. `product-item.sh verify-created "$RUN/keychain"`，须退出 0。
7. ⌘Q（或经菜单退出）后再次 launch；期望修订 1 为实际选用、凭证「可用」、Run 面板可派发，截图。
8. 发送 `Check durio-fake:echo-key-stream`（以 `Check ` 开头，避开 11-04 观察到的首字母自动大写）。期望输出 `echo Bearer [REDACTED]`、Trace 凭证来源为「登录钥匙串 durio-acceptance-69（设置修订 1）」，截图；`/__fake/requests` 只保存 URL、`authOk`、场景，期望 `authOk: true`。
9. 退出 durio；SIGTERM 假上游；确认 47069 无监听、无本轮 durio 进程。
10. 归档 `$BASE/app.log`。
11. 脱敏：`grep -rlF <合成值> "$BASE" "$RUN"` 须无输出（退出码 1）。
12. `product-item.sh delete "$RUN/keychain"`，须退出 0 并生成 `cleanup-confirmed`。
13. 第 10–12 步都成功后 `rm -rf "$BASE"`；再 `stat` 第 1 步的三个默认路径，须与第 1 步相同。

## 5. 停止条件

任一出现即停止；先清理本轮已确认创建的合成条目（A 由测试自删／脚本回验；B 只在已有 `created-confirmed` 时用 `product-item.sh delete`）并回验，再回报：

- 预期外的提示或授权对话框（第 2 节：任何对话框都算）；
- 同名条目已存在（前置查询 present）；
- 触及任何其他凭证；
- 需要签名、TCC 或默认数据区；
- `df -h /` 可用低于 4 GiB；
- 固定对象不符、脚本退出码非 0、假上游退出或端口被占用。

## 6. 69 产品修复 5bdf4c00 的当前补证

5bdf4c00 的原件（RED、最终 hook、覆盖、seed binding）已确认不可恢复。本轮在当前候选上用 `pnpm check:evidence` 新目录对其三项受理用例跑 GREEN：

- 拒绝后重试污染：`model_settings::tests::a_refused_credential_does_not_block_a_later_valid_save`
- 拒写后普通字段污染：`model_settings::tests::a_failed_keychain_write_saves_nothing`
- 在途输入污染：`model_settings::tests::overlapping_saves_protect_pending_inputs_and_keep_independently_observed_credentials`

这是对缺失原件的当前补证，不是原件；代码已修，不制造 RED。
