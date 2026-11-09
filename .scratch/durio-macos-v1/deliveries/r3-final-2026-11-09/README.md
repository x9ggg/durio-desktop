# R3 final：最终候选 9c8d8c95 冻结 A、重建 B、Apple Development 签名（2026-11-09）

授权：R3（用户已授权），ADR 0003 已修订为 Apple Development 身份。本单不含 K2、T1、76，**未启动任何 App**。

## 结论

PASS。A、B 都从 `9c8d8c95c0e5fd236c0c636b98ba9f97920a6e36`（tree `96ff0951…`）构建，签名身份 `97D3EFB6F2741CE2124928DD9DF16FD00071FA23`（Team `4WSZ5T33CY`）。`codesign --verify --deep --strict` 两者 exit 0；`record.py` 两者 `explained=true`；A、B 互相满足对方 DR。全程无钥匙串或信任提示（sign.sh 90 s 看门狗未触发，无截图）。

## 1. 普通 hook（[01-ordinary-hook/](01-ordinary-hook/)）

- `lockf heavy.lock` 内跑 `pnpm check`，本树独立 `./target`，`CARGO_INCREMENTAL=0`，exit 0，11:00:16Z–11:07:14Z，前后 HEAD 均为候选、产品 clean。
- 计数：Rust 23 组 1122 passed／0 failed／26 ignored（Desktop 单测 990 passed／22 ignored）；Node：apps/desktop 423/423、packages/gateway 48/48、scripts 142/142。
- 保留（APFS clone，`/Users/nineofour/Durio-artifacts/2026-11-09/final-9c8d8c95/hook/`）：supervisor `c4662d5a…636c`，Desktop 单测二进制 `804b69d1…71fe`。两者与 ccd84d80 轮相同（产品字节未变）。
- `hook-binding.json` SHA `bccca461…2bb7`。

## 2. 冻结 A（参数 [params-a.json](params-a.json)，证据 [build-a/](build-a/)）

- `guard.py bind` → `prepare.py` → `guard.py preflight build` → 经锁 `pipeline.py` frontend／gateway／stage／bundle-a（`--no-sign --no-binary-patching`）。开始时可用 7.0 GiB；targetDir 为已有 `./target`，只适用 4 GiB 门槛。
- 冻结件：`final-9c8d8c95/a/durio.app.frozen-unsigned`（APFS clone，204 文件＋1 符号链接，与绑定逐文件一致，[frozen-a-verify.json](frozen-a-verify.json)）；绑定 `final-9c8d8c95/a-binding.json` SHA `48784219…e6ef`。原件在 `final-9c8d8c95/base-f9a/a/`（构建基址 `/private/tmp/f9a` 结束后整体 mv 进来，同卷 rename；绑定里的 `frozen` 字段仍写旧路径）。

## 3. 重建 B（[params-b.json](params-b.json)，证据 [build-b/](build-b/)）

- 与 A 只差 base／targetDir／nIdentifier／evidenceRoot。A 后可用 6.2 GiB < 8 GiB，按指示清空本树 `./target`（[target-cleanup.txt](target-cleanup.txt)）后到 8.8 GiB，全新 `target-b` 从零编译。
- 输入核对（[a-b-input-compare.json](a-b-input-compare.json)）：339 个产品文件 SHA 相同；`frontend.json` 逐字节相同；Gateway 输出目录逐文件相同；staging 只有 `tauri.tier-a.json`（含 base 绝对路径）不同，`resource-manifest.json` 唯一差异是该文件哈希。`shellOverlaySha256`／`guardSha256` 不同仅因 N 壳 identifier（tf9a／tf9b），本单不构建 N。
- 冻结 B：`final-9c8d8c95/b/durio.app.frozen-unsigned`，`b-binding.json` SHA `158fc2d3…388a`。204 文件中只有 `Contents/MacOS/durio-desktop` 不同（A `07f205e1…`，B `0337167b…`）。

## 4. 签名（[sign.sh](sign.sh)：仅身份换为 97D3EFB6…，清单、entitlements、顺序不变）

签名对象为 `final-9c8d8c95/signed/{a,b}/durio.app`（冻结件 clone，签前逐文件核对，[sign-clone-a-verify.json](sign-clone-a-verify.json)／[-b](sign-clone-b-verify.json)）。entitlements 来自各自 src，SHA `host.plist 55a9c3db…`、`node.plist b43515a8…`（[entitlements-sha.txt](entitlements-sha.txt)）。

| 对象 | Identifier | A CDHash | B CDHash | Team |
| --- | --- | --- | --- | --- |
| Pi `darwin-platform.node` | `darwin-platform` | `f40f105eb351c08dd395cb9df4301b3a8761792d` | 同 A | 4WSZ5T33CY |
| `durio-supervisor` | `durio-supervisor` | `c78815b312b4fdfe135789b4120748627271deec` | 同 A | 4WSZ5T33CY |
| `Helpers/node` | `app.durio.desktop.dev.node` | `ba4878b61f2fdffb01899454cb180afc05fafae0` | 同 A | 4WSZ5T33CY |
| 外层 `.app` | `app.durio.desktop.dev` | `5dfe72ac668e2930a04a50747f1a13c768926c37` | `5656207c71ac1d9a5c340483c95670225c1df6ee` | 4WSZ5T33CY |

Codex 三个 Mach-O 保留 OpenAI 签名（Team `2DC432GLL2`），各自 `verify --strict` exit 0。外层 DR（A、B 相同）：

```
identifier "app.durio.desktop.dev" and anchor apple generic and certificate leaf[subject.CN] = "Apple Development: tzp960806@outlook.com (5KXW2QU399)" and certificate 1[field.1.2.840.113635.100.6.2.1] /* exists */
```

- `verify --deep --strict`：A、B exit 0，valid on disk，satisfies its Designated Requirement（[inner-summary.txt](inner-summary.txt)、`signed-{a,b}/record.json`）。
- 哈希对应：两者 200 不变、4 个签名 Mach-O 改变、新增 `_CodeSignature/CodeResources`（A、B 相同 `740f7df8…`），无删除，`explained=true`。
- 交叉 DR：A 满足 DR(B)、B 满足 DR(A)，explicit requirement satisfied，exit 0（[cross-dr.txt](cross-dr.txt)；首次误写 `-R=` 语法报错，已记录并重跑）。
- 签后主程序 SHA 见 [signed-key-hashes.txt](signed-key-hashes.txt)。

## B1–B4

| 项 | A | B |
| --- | --- | --- |
| B1 commit／tree | `9c8d8c95c0e5fd236c0c636b98ba9f97920a6e36`／`96ff0951c5fa5f9e3195999ceda3747113f55634` | 同左（重新 archive，全新 target-b） |
| B2 签名 `.app`（供 76） | `/Users/nineofour/Durio-artifacts/2026-11-09/final-9c8d8c95/signed/a/durio.app` | `/Users/nineofour/Durio-artifacts/2026-11-09/final-9c8d8c95/signed/b/durio.app` |
| B3 主程序与清单 | 未签 `07f205e1…`；签后 `715ef6ff…`；`a-binding.json`＋`signed-a/record.json` | 未签 `0337167b…`；签后 `b4df8573…`；`b-binding.json`＋`signed-b/record.json` |
| B3 随包版本 | Node v26.13.0、Codex 0.166.0、Pi SDK `@earendil-works/pi-coding-agent` 1.4.0、Gateway 0.1.0 | 同左 |
| B4 签名身份 | Apple Development: tzp960806@outlook.com (5KXW2QU399)，SHA-1 `97D3EFB6F2741CE2124928DD9DF16FD00071FA23`，Team `4WSZ5T33CY`，登录钥匙串；DR 见上 | 同左 |

## 给 76 的注意

- 两个签名 bundle 均未启动；启动前复核上表 CDHash（或重跑 `record.py`）。未写数据区 override，直接启动会进入默认 `.dev` 数据区。
- 已签 bundle 带 `.app` 后缀，位于 `~/Durio-artifacts`（不受 iCloud 同步），勿双击／`open`，直到 76 按授权执行。
- 遗留：本树 `target-b`（1.7 GiB）未删；结束时可用空间 `/` 视图 4.4 GiB、Data 卷 5.9 GiB。
