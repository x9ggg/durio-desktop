# repair74 Codex 布局：Mach-O 留在 Helpers，非代码文件移到 Resources，清单用相对链接（2026-11-09）

协调者在 15:2x 裁定采用 A，ADR 0003 不改。Codex 的 Mach-O 留在 `Contents/Helpers/codex/`，并保留 OpenAI 原签名。`LICENSE`、`NOTICE`、`RIPGREP-LICENSE-MIT`、`package.json` 和 `vendor/aarch64-apple-darwin/codex-package.json` 移到 `Contents/Resources/durio/codex/`。包根原位放一个相对符号链接 `Helpers/codex/vendor/aarch64-apple-darwin/codex-package.json`，指向 `../../../../Resources/durio/codex/vendor/aarch64-apple-darwin/codex-package.json`。

## 结论

- 用 Tauri CLI 2.12.4 实跑 `tauri build --no-sign --no-binary-patching`（经锁），`bundle.macOS.files` 里的相对符号链接原样保留。证据：[tauri-symlink-probe.txt](tauri-symlink-probe.txt)。
- 最终代码 staging 出的真实布局（真实 Node、Codex、Gateway，UI 用夹具）经同一 bundler 打包后，在临时副本上按由内到外的顺序做 adhoc 签名：`.node`、Node、外层（`host.plist`）全部成功，`codesign --verify --deep --strict` 通过。Codex 三个二进制仍是 TeamIdentifier=2DC432GLL2，各自 `--verify --strict` 通过。在已签副本里只读执行 `bin/codex sandbox -- sh -c 'command -v rg'`，命中 `Helpers/codex/…/codex-path/rg`。App 没有启动。证据：[staged-bundle-sign.txt](staged-bundle-sign.txt)，staging 脚本：[stage-run.ts](stage-run.ts)。
- 顶层 `package.json` 现在只放在 Resources。在已签副本中运行 `codex --version`（`codex-cli 0.166.0`）、`codex features list` 和上面的 `sandbox` 都正常，结论是：未发现顶层 `package.json` 的运行时依赖，且已实测。真正有依赖的是 `codex-package.json`：删掉它，`codex-path` 就不会进入 `PATH`。证据：[probe.txt](probe.txt)。

## 改动

- `scripts/tier-a/stage.ts`
  - `stagedRuntimePath` 按 lock 中的 `executable` 分流 Codex 文件：可执行文件放 Helpers，其余放 `Resources/durio`。
  - staging 时创建清单链接。
  - `verifyFiles` 对清单里的链接条目核对 `readlink`。
  - `verifyStagedRuntimes` 要求链接正好指向 Resources 中的 Codex 清单，即使 manifest 已被改成一致也不放过。
- `scripts/tier-a/files.ts`
  - `filesIn` 接受符号链接，但只接受相对路径、不离开调用根、目标存在且为普通文件的链接。
  - `inventory` 把链接记录成 `{path, link}`。
  - 源目录（前端、Gateway）里指向外部的链接同样会被拒绝。
- `tauriConfig` 不变：`Resources/durio` 已经覆盖新的 Codex 资源目录。

## TDD 证据（`.scratch/checks/repair74-codex-layout/`）

| 目录 | 阶段 | 内容 |
| --- | --- | --- |
| `01-red` | RED | Helpers 下出现 `LICENSE`，不是 Mach-O；`Resources/durio/codex/NOTICE` 缺失 |
| `02-green` | 首次 GREEN 失败（保留） | `verifyFile` 拒绝链接（`asset is not a regular file`），引出清单链接条目 |
| `03-green` | GREEN | 17/17 |
| `04-red` | RED | 绝对路径链接被接受 |
| `05-green` | GREEN | 18/18 |
| `06-red` | RED | 链接改指向 `package.json` 并同步改写 manifest 后仍被接受 |
| `07-green` | GREEN | 18/18 |
| `08-green-final` | GREEN | 删除冗余必需项后 18/18 |

`scripts/tier-a/` 全部 31 个用例通过，`tsc -p scripts/tier-a` 和 prettier 均通过。

## 质量（`.scratch/checks/repair74-codex-layout/quality`、`mutation`）

- **CRAP**：变更函数最高为 `verifyInventory` 和 `verifyStagedRuntimes`，各 7.0；`assertPackageLink` 5.0，`filesIn` 4.0，`stagedRuntimePath` 4.0，`verifyFiles` 4.0，`stageResources` 3.0，`inventory` 2.0。覆盖率来自 node `--experimental-test-coverage` 生成的 lcov。
- **Dryer**：阈值 0.8，`scripts/tier-a` 下没有候选。
- **Mutator**：在 scratchpad 的 APFS 克隆中运行，结束时源码与本树逐字节一致。
  - `00-invalid-baseline`：克隆缺少 `pnpm-lock.yaml`，基线报 RUNNER_ERROR，结果保留。
  - 自动变异：变更行共 9 个，9 个全部 KILLED。中途出现过一个存活：`files.ts:56 0 -> 1`，原因是越界链接测试只覆盖了多层越界；改为只越出一层之后被杀死。
  - 手工变异：mutator 看不到的变更点共 8 个，7 个 KILLED。M8（把链接从 `requiredStagedFiles` 中删掉）是等价变异，因为 `verifyStagedRuntimes` 的 `readlinkSync` 已经覆盖这种情况，所以按「先减后加」删除了这一冗余项。

## 历史

本目录第一次提交（`f5a29cc0d`）按停止条件回报：运行时依赖同目录的 `codex-package.json`，并列出 A、B、C 三个选项。协调者随后选择 A。

## 未做与风险

- 提交 `8b0db90cb` 的普通 hook 通过（`pnpm check` exit 0：cargo 1119 通过、26 ignored、0 失败；desktop 421、gateway 48、scripts 138 通过），原始日志见 `.scratch/checks/repair74-codex-layout/09-commit-hook/`。
- 没有用 Durio Dev 身份签名，没有启动 App，没有重新冻结 A，也没有构建真实产品 `.app`。R3 需要在本修复整合后重新冻结 A，再继续签名。
- 前端或 Gateway 源目录中合法的包内链接，会被 `copyFile` 跟随并复制成普通文件。目前这两个源目录都不含链接。

## 复审修复（候选 3ec4c3fb 的 Standards／Spec 复审）

复审原文：`/Users/nineofour/Documents/Durio-handoffs/2026-11-09/review-3ec4c3fb/`。四项确定问题都已修复，可选 smell 未处理。

1. **S1／Spec b（P2）：符号链接放行范围过宽。**
   - `filesIn` 恢复为遇到符号链接一律拒绝，前端、Gateway 和 gatewayBundle 都适用。新增的可选参数 `link` 只放行一个指定的相对路径。
   - stage 只把 `codexManifestLink` 传给 `filesIn`、`inventory` 和 `verifyInventory`；manifest 中其他路径的链接条目会报 `unexpected link`。
   - 原来的 `assertPackageLink` 已删除。链接是否越界不再单独判断，改为要求链接目标与常量完全相同：`../../../../Resources/durio/codex/vendor/aarch64-apple-darwin/codex-package.json`，它落在 `Contents/` 内。
2. **Spec a（P3）：Helpers 只放代码。** `verifyStaged` 按真实磁盘遍历 `Contents/Helpers`。除那一条已知链接外，每个文件都要通过 `assertArm64Executable`；该函数加了标签参数，supervisor 也复用它。
3. **S3（P3）：manifest 在边界只解析一次。** 新增 `parseIdentity`，把条目解析成判别联合。条目必须恰好是 `{path, sha256}` 或恰好是 `{path, link}`；两种字段都有、或都没有，就报 `invalid <manifest> entry`。`verifyInventory` 返回的 map 顺带只保留 sha 条目（S5）。
4. **S2／Spec c（P3）：带标签的诊断。** 新增 `verifyLink`，`verifyFiles` 和 `verifyStagedRuntimes` 共用它。链接缺失时报 `<label>: missing asset`，被换成普通文件或目标不对时报 `<label>: link target mismatch`，不再抛原始的 ENOENT 或 EINVAL。

### RED／GREEN（`.scratch/checks/repair74-codex-layout/`）

| 目录 | 阶段 | 内容 |
| --- | --- | --- |
| `10-red` | INVALID（保留） | 夹具路径多写了一层 `../`，失败原因与被测行为无关 |
| `11-red` | 被 12 取代（保留） | Codex 链接改指向时，报错被通用链接规则抢先，未拆分观察 |
| `12-red` | RED | 用例拆分后，「额外链接（Gateway 入口改成链接、Helpers 里新增指向 frontend 的链接）在 manifest 同步改写后被接受」实际复现 |
| `13-green` | GREEN | 19/19 |
| `14-red` | RED | Helpers 下多出非 Mach-O 文件，manifest 同步改写后 `--verify` 的 exit 为 0 |
| `15-green` | GREEN | 20/20 |
| `16-red` | RED | 同时带 `link` 和 `sha256` 的条目被接受 |
| `17-green` | GREEN | 21/21 |
| `18-red-on-3ec4c3fb` | RED | 诊断格式已随 S1 修复一并落地，所以在复审候选 3ec4c3fb 的源码克隆上跑新测试：原始 ENOENT 被复现。该次运行中，本轮全部 5 个新增或改写的用例都失败 |
| `19-green` | GREEN | 22/22 |

`scripts/tier-a/` 全部 35 个用例通过，tsc 和 prettier 均通过。用最终代码重新 staging 真实布局后，`--verify` 通过，布局清单与之前一致，见 [review-fix-restage.txt](review-fix-restage.txt)。打包层面的 adhoc 签名和 `rg` 探测沿用前一轮结果：布局字节完全相同，本轮只改了校验。

### 质量（`quality-review/`、`mutation-review/`）

- **CRAP**：变更函数最高为 `parseIdentity` 和 `verifyInventory`，各 7.0；`verifyStagedRuntimes` 6.0，`filesIn` 和 `verifyStaged` 5.0，`verifyLink` 4.0，其余都低于 4。
- **Dryer**：阈值 0.8，无候选。
- **变异**：自动变异 22 个，全部 KILLED；手工变异 N1–N10，全部 KILLED。在 APFS 克隆中运行，结束后源码逐字节恢复。

### 仍未处理

- Spec a-2：裁定还没有回写到票 21／32，由协调者处理。
- 可选 smell 中的 S4、S8 已随 S1 一起消失，S5 被顺带修掉；S7 只消除了 `files.ts` 那一处，测试里的 `startsWith('..')` 还在；S6、S9、S10 未处理。

提交 `d347ecbae` 的普通 hook 通过：`pnpm check` exit 0；cargo 1122 通过、26 个 ignored、0 失败；desktop 421、gateway 48、scripts 142 通过。原始日志在 `.scratch/checks/repair74-codex-layout/20-commit-hook/`。
