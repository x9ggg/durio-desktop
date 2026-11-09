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
