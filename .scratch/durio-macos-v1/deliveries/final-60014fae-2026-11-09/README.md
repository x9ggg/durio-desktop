# 四分支合并后的 Tier A 候选 60014fae：合并、普通 hook、构建并签名 A／B（2026-11-09）

执行者：Claude Code merger／builder 子 agent（单写者）。**未启动任何 App**；运行中的 A（pid 3298）和默认数据区未动；未改钥匙串、TCC 或信任设置。未推送、未合 main、未写 GitHub。

## 结论

PASS。合并无冲突；合并后 `pnpm check` exit 0；A、B 都从 `60014faec01d83b429ed7feee6cf6af824660595`（tree `ebe0ebf2ea4848937a1e5b44156d28b2ad84ebf1`）构建，签名身份 `97D3EFB6F2741CE2124928DD9DF16FD00071FA23`（Team `4WSZ5T33CY`），`codesign --verify --deep --strict` 都是 exit 0，`record.py` 都是 `explained=true`，A、B 互相满足对方 DR。

## 1. 合并（INT `codex/p1-remaining`，起点 `28b17475`）

| 顺序 | 分支 | 头 | 方式 | INT 结果 |
| --- | --- | --- | --- | --- |
| 1 | `codex/p1-62-label-evidence` | `53df1c61` | 快进（起点即其父） | `53df1c61` |
| 2 | `codex/p1-fix-mono-dash` | `08bfc9fb` | `--no-ff` | `c1456b54` |
| 3 | `codex/p1-fix-r5-offline` | `25e2bb45` | `--no-ff` | `edbf6861` |
| 4 | `codex/p1-fix-s6-command-match` | `4116eb9e` | `--no-ff` | `60014fae` |

四条分支都基于 `28b17475`，改动路径两两不相交（`git diff --name-only` 交集为空），四次合并都没有冲突。

## 2. 普通 hook（[01-ordinary-hook/](01-ordinary-hook/)）

- `lockf heavy.lock` 内在 INT 跑 `pnpm check`，本树 `./target`（`/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/target`），`CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2 RUST_TEST_THREADS=4`。15:45:37Z–15:50:35Z，exit 0，前后 HEAD 都是 `60014fae`，clean。
- 计数：Rust 23 组 1128 passed／0 failed／26 ignored（Desktop 单测 996 passed／22 ignored）；Node：apps/desktop 425/425、packages/gateway 48/48、scripts 142/142。
- 运行前 INT 缺 Codex sidecar：从 `durio-p1-fix-s6-command-match` APFS 克隆 `apps/desktop/sidecars/codex`，`fetch-sidecars --verify-only` 通过（该目录被 `.gitignore` 忽略）。
- 保留（APFS clone，`~/Durio-artifacts/2026-11-09/final-60014fae/hook/`）：supervisor `ad4d0141…6958`，Desktop 单测二进制 `18ea10c8…3d4e`。`hook-binding.json` SHA `aa31bf75…1cfa`。

## 3. 构建 A、B（[params-a.json](params-a.json)、[params-b.json](params-b.json)；[build.sh](build.sh)、[build.log](build.log)）

流程与 9c8d8c95 相同（[r3-final](../r3-final-2026-11-09/README.md)）：`guard.py bind` → `prepare.py` → `guard.py preflight build` → 经锁 `pipeline.py` frontend／gateway／stage（含 `stage.ts --verify`）／bundle-a（`--no-sign --no-binary-patching`）。脚本取自 INT 内 [p1-native-final-2026-11-09/scripts](../p1-native-final-2026-11-09/scripts/)。

- A：base `/private/tmp/m60a`，targetDir 本树 `./target`。B：base `/private/tmp/m60b`，targetDir 全新 `~/Durio-artifacts/2026-11-09/final-60014fae/target-b`（从零编译）。两者只差 base／targetDir／nIdentifier／evidenceRoot。证据根在 INT 外，构建期间 INT 保持 clean。
- `stage.ts --verify`：stage 和 bundle-a 两次都是 exit 0（「Tier A resource verification passed」）。
- 输入核对：340 个产品文件 SHA 相同；`frontend.json` 逐字节相同；staging 只有 `tauri.tier-a.json`（含 base 绝对路径）和 `resource-manifest.json` 不同。
- 冻结件 204 文件＋1 符号链接，与绑定逐文件一致（[frozen-a-verify.json](frozen-a-verify.json)、[-b](frozen-b-verify.json)）。A、B 只有 `Contents/MacOS/durio-desktop` 不同。`a-binding.json` SHA `55148afc…f3d1`，`b-binding.json` `06abcb08…ee55`。
- Codex 布局：`Contents/Helpers` 下只有 4 个 Mach-O（Node、codex、codex-code-mode-host、rg），另有唯一一个符号链接 `codex/vendor/aarch64-apple-darwin/codex-package.json → ../../../../Resources/durio/codex/vendor/aarch64-apple-darwin/codex-package.json`。
- 构建结束后两个 base 整体移入 `final-60014fae/base-m60{a,b}/`（同卷 rename；绑定里的 `frozen` 字段仍写 `/private/tmp` 原路径）。

## 4. 签名（[sign.sh](sign.sh)：逐字复制 r3-final，只改注释行）

签名对象为 `final-60014fae/signed/{a,b}/durio.app`（冻结件 clone，签前逐文件核对，[sign-clone-a-verify.json](sign-clone-a-verify.json)／[-b](sign-clone-b-verify.json)）。entitlements SHA `host.plist 55a9c3db…`、`node.plist b43515a8…`（[entitlements-sha.txt](entitlements-sha.txt)），与 9c8d8c95 相同。

| 对象 | Identifier | A CDHash | B CDHash | Team |
| --- | --- | --- | --- | --- |
| Pi `darwin-platform.node` | `darwin-platform` | `f40f105eb351c08dd395cb9df4301b3a8761792d` | 同 A | 4WSZ5T33CY |
| `durio-supervisor` | `durio-supervisor` | `4695a973b79a16174d8a7c01f5efb16749c298eb` | 同 A | 4WSZ5T33CY |
| `Helpers/node` | `app.durio.desktop.dev.node` | `ba4878b61f2fdffb01899454cb180afc05fafae0` | 同 A | 4WSZ5T33CY |
| 外层 `.app` | `app.durio.desktop.dev` | `bace870560fe3297f4c7af41a8268de1f21759cd` | `cf443a4b7343be77e01d055d4e4316f3fb87d926` | 4WSZ5T33CY |

Codex 三个 Mach-O 保留 OpenAI 签名（Team `2DC432GLL2`），各自 `verify --strict` exit 0。外层 DR（A、B 相同）：

```
identifier "app.durio.desktop.dev" and anchor apple generic and certificate leaf[subject.CN] = "Apple Development: tzp960806@outlook.com (5KXW2QU399)" and certificate 1[field.1.2.840.113635.100.6.2.1] /* exists */
```

- `codesign -dv --verbose=4`、`-d -r-`、`--verify --deep --strict -v`、`spctl` 原文：[signed-a/codesign-receipt.txt](signed-a/codesign-receipt.txt)、[signed-b/codesign-receipt.txt](signed-b/codesign-receipt.txt)。deep strict 两者 exit 0，valid on disk，satisfies its Designated Requirement。
- `spctl --assess --type execute`（仅供参考）：两者 `rejected`，exit 3。Apple Development 签名未公证，符合预期，不作判定依据。
- 哈希对应（[signed-a/record.json](signed-a/record.json)、[signed-b/record.json](signed-b/record.json)）：200 不变、4 个签名 Mach-O 改变、新增 `_CodeSignature/CodeResources`（A、B 相同 `0b307b77…e7`），无删除，`explained=true`。
- 交叉 DR：A 满足 DR(B)，B 满足 DR(A)，exit 0（[cross-dr.txt](cross-dr.txt)）。
- bundle 全文件 SHA-256 清单：[signed-a/bundle-sha256.txt](signed-a/bundle-sha256.txt)（205 行，清单 SHA `4c354240…b724`）、[signed-b/bundle-sha256.txt](signed-b/bundle-sha256.txt)（`72189d3c…e47c`）；签后主程序 A `11829753…7556`、B `8ac9381c…eead`（[signed-key-hashes.txt](signed-key-hashes.txt)）。
- 签名全程无钥匙串或信任提示（90 s 看门狗未触发）。

## 给原生复核

- 签名 bundle：`/Users/nineofour/Durio-artifacts/2026-11-09/final-60014fae/signed/a/durio.app`、`…/signed/b/durio.app`。都没有启动过；启动前复核上表 CDHash。外层 DR 与 9c8d8c95 相同，钥匙串条目的 ACL 理论上可沿用。
- 复核顺序按协调者计划：74 首次使用 → S6 → mono-dash → R5。
- 遗留：`final-60014fae/target-b`（B 的独立 target）未删。
