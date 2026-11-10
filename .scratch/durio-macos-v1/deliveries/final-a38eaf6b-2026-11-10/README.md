# 集成候选 a38eaf6b：普通 hook、构建并签名 Tier A 包 A（2026-11-10）

执行者：Claude Code builder 子 agent（单写者）。**未启动任何 App**，新 A 也没有启动。钥匙串、TCC、信任设置都没有改。未推送、未改 main、未写 GitHub。

**B 未构建、未签名**：本次用户授权范围只含「签名 A」，因此 `build.sh` 去掉了 B 的循环，也没有 `params-b.json`、A／B 输入核对和 A／B 交叉 DR。

## 结论

PASS。A 从集成分支 `codex/p1-followups-77-83` 的 `a38eaf6b3071132b5b9f316a3cc88cd343bea78d`（tree `d3aa4387c4268615a3c0b1ce84099dc212503b8a`）构建，签名身份 `97D3EFB6F2741CE2124928DD9DF16FD00071FA23`（Team `4WSZ5T33CY`）。`codesign --verify --deep --strict` exit 0，`record.py` 给出 `explained=true`。外层 DR 与 048ea270 的 A 逐字相同。

相对 main 的产品改动见票 77–83（`apps/desktop` 前端与 `src-tauri`、`GLOSSARY.md`；`crates/` 没有改动）。

## 1. 记录 worktree 与运行时

- worktree：`/Users/nineofour/Durio-desktop/.claude/worktrees/native-a38eaf6b`，分支 `codex/p1-native-a38eaf6b`，起点 `a38eaf6b3`。构建全程 HEAD 为 `a38eaf6b3`，工作树 clean；本记录在构建与签名结束后才写入。
- `pnpm install --frozen-lockfile`；`apps/desktop/sidecars/{codex,node,runtime-provenance.json}` 从主 checkout 用 `cp -cRP` 复制，`fetch-sidecars --verify-only` 通过（[sidecars-verify.txt](01-ordinary-hook/sidecars-verify.txt)）。
- 产物根：`/Users/nineofour/Durio-artifacts/2026-11-10/final-a38eaf6b/`。开始前可用空间约 74 GiB。

## 2. 普通 hook（[01-ordinary-hook/](01-ordinary-hook/)）

`guard.py bind` 要求一份普通 hook 绑定，记录 hook 实际产出的 supervisor 与 Desktop 单测二进制；本候选此前没有这份绑定，因此按 048ea270 记录第 2 节补跑了一次。

- 经 `scripts/agent-checks/heavy.sh` 在 worktree 跑 `pnpm check`（[run.sh](01-ordinary-hook/run.sh)），target 为本树全新的 `./target`，`CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2 RUST_TEST_THREADS=4`。12:56:59Z–13:03:51Z，exit 0；前后 HEAD 都是 `a38eaf6b`，dirty=0。
- 计数：Rust 23 组，1129 passed／0 failed／26 ignored（其中 Desktop 单测 997 passed／22 ignored）。Node：apps/desktop 430/430、packages/gateway 48/48、scripts 145/145。
- 保留件（APFS clone，`final-a38eaf6b/hook/`）：supervisor `1a62095c…e316`（本次 hook 内编译），Desktop 单测二进制 `d0f0a454…716a`。`hook-binding.json` 的 SHA 为 `280b4bf1…0b58`。

## 3. 构建 A（[params-a.json](params-a.json)；[build.sh](build.sh)、[build.log](build.log)）

流程同 048ea270：`guard.py bind` → `prepare.py` → `guard.py preflight build` → 经 `heavy.sh` 依次跑 `pipeline.py` 的 frontend、gateway、stage（含 `stage.ts --verify`）、bundle-a（`--no-sign --no-binary-patching`）。脚本取自本 worktree 的 [p1-native-final-2026-11-09/scripts](../p1-native-final-2026-11-09/scripts/)。`build.sh` 由 048ea270 版复制而来，只改了路径、注释并去掉 B。

- base 为 `/private/tmp/ma38`，targetDir 为本树 `./target`，nIdentifier `app.durio.tma38`。`heavyLock` 改为 `heavy.sh` 使用的 `/Users/nineofour/Durio-desktop/.git/durio-heavy.lock`，`pipeline.py` 的持锁检查据此通过。
- `prepare.py` 的 7 处覆盖锚点在本候选上都命中一次。
- 13:05:05Z–13:06:08Z，7 个子步骤全部 exit 0；stage 与 bundle-a 都输出「Tier A resource verification passed」。
- 冻结件为 204 个文件加 1 个符号链接，与绑定逐文件一致（[frozen-a-verify.json](frozen-a-verify.json)）。[a-binding.json](a-binding.json) 的 SHA 为 `3b1fbe8e…1580`。
- Codex 布局与之前相同：`Contents/Helpers` 下只有 4 个 Mach-O，唯一的符号链接是 `codex/vendor/aarch64-apple-darwin/codex-package.json → ../../../../Resources/durio/codex/vendor/aarch64-apple-darwin/codex-package.json`。
- 构建结束后 base 整体移到 `final-a38eaf6b/base-ma38/`。绑定里的 `frozen` 字段仍是 `/private/tmp` 下的原路径。

## 4. 签名（[sign.sh](sign.sh)）

`sign.sh` 由 048ea270 版逐字复制，只改注释行。签名对象是 `final-a38eaf6b/signed/a/durio.app`，由冻结件 clone 而来，签名前逐文件核对过（[sign-clone-a-verify.json](sign-clone-a-verify.json)）。entitlements 的 SHA 为 `host.plist 55a9c3db…`、`node.plist b43515a8…`（[entitlements-sha.txt](entitlements-sha.txt)），与 048ea270 相同。身份见 [identity-check.txt](identity-check.txt)。

| 对象 | Identifier | CDHash | Team |
| --- | --- | --- | --- |
| Pi `darwin-platform.node` | `darwin-platform` | `f40f105eb351c08dd395cb9df4301b3a8761792d`（同 048ea270） | 4WSZ5T33CY |
| `durio-supervisor` | `durio-supervisor` | `a955fc59465ce2e574466774ccdfa7cb356e0d7c` | 4WSZ5T33CY |
| `Helpers/node` | `app.durio.desktop.dev.node` | `ba4878b61f2fdffb01899454cb180afc05fafae0`（同 048ea270） | 4WSZ5T33CY |
| 外层 `.app` | `app.durio.desktop.dev` | `f82df176b5c6bb84eaccc8f64b4e6f562832b576` | 4WSZ5T33CY |

supervisor 的 CDHash 与 048ea270 的 `4695a973…` 不同。`crates/` 相对 main 没有改动；推测原因是 debug 产物内嵌了源码绝对路径，而本次从新 worktree 路径重新编译。未进一步核实。

Codex 的三个 Mach-O 保留 OpenAI 签名（Team `2DC432GLL2`），各自的 `verify --strict` 都是 exit 0。外层 DR 与 048ea270 的 A 逐字相同，048ea270 A 的 DR 作为显式要求校验新 A 也是 exit 0（[cross-dr.txt](cross-dr.txt)）：

```
identifier "app.durio.desktop.dev" and anchor apple generic and certificate leaf[subject.CN] = "Apple Development: tzp960806@outlook.com (5KXW2QU399)" and certificate 1[field.1.2.840.113635.100.6.2.1] /* exists */
```

- `codesign -dv --verbose=4`、`-d -r-`、`--verify --deep --strict -v`、`spctl` 的原始输出：[signed-a/codesign-receipt.txt](signed-a/codesign-receipt.txt)。deep strict exit 0，valid on disk，satisfies its Designated Requirement。
- `spctl --assess --type execute` 仅供参考：`rejected`，exit 3。Apple Development 签名没有公证，这是预期结果，不作判定依据。
- 哈希对应（[signed-a/record.json](signed-a/record.json)）：200 个文件不变，4 个签名的 Mach-O 改变，新增 `_CodeSignature/CodeResources`（`0c48136d…f02d`），没有删除，`explained=true`。
- bundle 全文件 SHA-256 清单：[signed-a/bundle-sha256.txt](signed-a/bundle-sha256.txt)（205 行，清单 SHA `05ce5922…b4c4`）。签名后主程序为 `ba88d278…e22e`（[signed-key-hashes.txt](signed-key-hashes.txt)）。
- 签名全程没有出现钥匙串或信任提示，90 s 看门狗未触发（[signed-a/sign.log](signed-a/sign.log)）。

## 给原生复核

- 签名 bundle：`/Users/nineofour/Durio-artifacts/2026-11-10/final-a38eaf6b/signed/a/durio.app`，没有启动过。启动前请复核上表的外层 CDHash `f82df176…b576`。外层 DR 与 048ea270 相同，钥匙串条目的 ACL 理论上可以沿用。
- 待原生复核的项见票 77、78、80 的记录。
- 本 worktree 保留，供原生验收执行者继续使用。
