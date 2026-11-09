# 两分支合并后的 Tier A 候选 048ea270：合并、普通 hook、构建并签名 A／B（2026-11-10）

执行者：Claude Code merger／builder 子 agent（单写者）。**未启动任何 App**，新 A 也没有启动。运行中的 A（候选 60014fae）和它的数据区都没有动。钥匙串、TCC、信任设置也没有改。未推送、未合 main、未写 GitHub。

## 结论

PASS。合并没有冲突。合并后跑 `pnpm check`，exit 0。A、B 都从 `048ea2708b913467293d3b181661e5ebb7eb88bb`（tree `69d5ffa994de2484d95746131fbfa121a1b0a6fe`）构建，签名身份 `97D3EFB6F2741CE2124928DD9DF16FD00071FA23`（Team `4WSZ5T33CY`）。两者的 `codesign --verify --deep --strict` 都是 exit 0，`record.py` 都给出 `explained=true`。A、B 互相满足对方的 DR，外层 DR 与 60014fae 逐字相同。

## 1. 合并（INT `codex/p1-remaining`，起点 `2475e11d`）

| 顺序 | 分支 | 头 | 方式 | INT 结果 |
| --- | --- | --- | --- | --- |
| 1 | `codex/p1-fix-plan-row-stale` | `cf2e079c` | 快进（起点就是它的父提交） | `cf2e079c` |
| 2 | `codex/p1-fix-review-card-layout` | `a63c45e8` | `--no-ff` | `048ea270` |

合并前用 `merge-tree` 试合并：两分支无冲突，结果 tree 是 `69d5ffa9`，与实际合并结果相同。相对 60014fae，产品改动只有 `apps/desktop/src/verificationView.ts`、`verificationView.test.ts` 和 `ReviewPanel.tsx` 三个文件，Rust、schema、协议都没有改。

- 分支 1 的评审见 handoff `review-cf2e079c/REVIEW.md`，无硬缺陷。排除项显示的新词「未判断」已由协调者接受。
- 分支 2 的评审见 `review-dd38875a/REVIEW.md`，含受影响复审，无硬缺陷。协调者接受了其中两项，记录如下：
  - (a) 最后一次变异之后，没有带收据的恢复检查。评审者用 18/18 PASS，以及 `ReviewPanel.tsx` 与 `4b62c3e1` 一致，确认源码事实上已经恢复。
  - (b) H3 存活变异只在 ≥400px 的宽度内等价。

## 2. 普通 hook（[01-ordinary-hook/](01-ordinary-hook/)）

- 在 INT 的 `lockf heavy.lock` 内跑 `pnpm check`。target 用本树的 `./target`（`/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/target`），环境 `CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2 RUST_TEST_THREADS=4`。时间 17:40:28Z–17:45:02Z，exit 0。运行前后 HEAD 都是 `048ea270`，工作树 clean。运行前 `fetch-sidecars --verify-only` 通过（[sidecars-verify.txt](01-ordinary-hook/sidecars-verify.txt)）。
- 计数：Rust 23 组，1128 passed／0 failed／26 ignored（其中 Desktop 单测 996 passed／22 ignored）。Node：apps/desktop 426/426（新增一个计划行用例）、packages/gateway 48/48、scripts 142/142。
- 保留件（APFS clone，`~/Durio-artifacts/2026-11-10/final-048ea270/hook/`）：supervisor `ad4d0141…6958`，Desktop 单测二进制 `18ea10c8…3d4e`。两者都与 60014fae 轮相同，因为 Rust 没有改动。`hook-binding.json` 的 SHA 为 `18751c28…958a`。

## 3. 构建 A、B（[params-a.json](params-a.json)、[params-b.json](params-b.json)；[build.sh](build.sh)、[build.log](build.log)）

流程与 60014fae 相同（[final-60014fae](../final-60014fae-2026-11-09/README.md)）：`guard.py bind` → `prepare.py` → `guard.py preflight build` → 在锁内依次跑 `pipeline.py` 的 frontend、gateway、stage（含 `stage.ts --verify`）、bundle-a（`--no-sign --no-binary-patching`）。脚本来自 INT 内的 [p1-native-final-2026-11-09/scripts](../p1-native-final-2026-11-09/scripts/)。`build.sh` 和 `sign.sh` 由 60014fae 版复制而来，只改了路径和注释行。

- A：base 为 `/private/tmp/m04a`，targetDir 为本树 `./target`。B：base 为 `/private/tmp/m04b`，targetDir 为全新的 `~/Durio-artifacts/2026-11-10/final-048ea270/target-b`，从零编译。两者只在 base、targetDir、nIdentifier、evidenceRoot 上不同。开始时可用空间约 21 GiB，结束时约 18 GiB。
- `stage.ts --verify`：A、B 的 stage 和 bundle-a 都是 exit 0，输出「Tier A resource verification passed」。
- 输入核对（[a-b-input-compare.json](a-b-input-compare.json)）：340 个产品文件的 SHA 相同；`frontend.json` 逐字节相同；staging 只有 `tauri.tier-a.json` 和 `resource-manifest.json` 不同。
- 冻结件为 204 个文件加 1 个符号链接，与绑定逐文件一致（[frozen-a-verify.json](frozen-a-verify.json)、[-b](frozen-b-verify.json)）。A、B 之间只有 `Contents/MacOS/durio-desktop` 不同（未签名时 A 为 `46e4d15c…`，B 为 `b3db5543…`）。`a-binding.json` 的 SHA 为 `cd257054…edad4`，`b-binding.json` 为 `75232123…ab32`。
- Codex 布局与之前相同：`Contents/Helpers` 下只有 4 个 Mach-O，唯一的符号链接是 `codex/vendor/aarch64-apple-darwin/codex-package.json → ../../../../Resources/durio/codex/vendor/aarch64-apple-darwin/codex-package.json`。
- 构建结束后，两个 base 整体移到 `final-048ea270/base-m04{a,b}/`。绑定里的 `frozen` 字段仍是 `/private/tmp` 下的原路径。

## 4. 签名（[sign.sh](sign.sh)）

签名对象是 `final-048ea270/signed/{a,b}/durio.app`，由冻结件 clone 而来，签名前逐文件核对过（[sign-clone-a-verify.json](sign-clone-a-verify.json)／[-b](sign-clone-b-verify.json)）。entitlements 的 SHA 为 `host.plist 55a9c3db…`、`node.plist b43515a8…`（[entitlements-sha.txt](entitlements-sha.txt)），与 60014fae 相同。

| 对象 | Identifier | A CDHash | B CDHash | Team |
| --- | --- | --- | --- | --- |
| Pi `darwin-platform.node` | `darwin-platform` | `f40f105eb351c08dd395cb9df4301b3a8761792d` | 同 A | 4WSZ5T33CY |
| `durio-supervisor` | `durio-supervisor` | `4695a973b79a16174d8a7c01f5efb16749c298eb` | 同 A | 4WSZ5T33CY |
| `Helpers/node` | `app.durio.desktop.dev.node` | `ba4878b61f2fdffb01899454cb180afc05fafae0` | 同 A | 4WSZ5T33CY |
| 外层 `.app` | `app.durio.desktop.dev` | `e98400f41caa74d2f232ed9e37361e7e8f431b29` | `77fd8675a00b7e363d9d2fdd37a5199cb67a81e2` | 4WSZ5T33CY |

Codex 的三个 Mach-O 保留 OpenAI 签名（Team `2DC432GLL2`），各自的 `verify --strict` 都是 exit 0。外层 DR（A、B 相同，与 60014fae 的 A、B 也逐字相同，见 [cross-dr.txt](cross-dr.txt)）：

```
identifier "app.durio.desktop.dev" and anchor apple generic and certificate leaf[subject.CN] = "Apple Development: tzp960806@outlook.com (5KXW2QU399)" and certificate 1[field.1.2.840.113635.100.6.2.1] /* exists */
```

- `codesign -dv --verbose=4`、`-d -r-`、`--verify --deep --strict -v`、`spctl` 的原始输出：[signed-a/codesign-receipt.txt](signed-a/codesign-receipt.txt)、[signed-b/codesign-receipt.txt](signed-b/codesign-receipt.txt)。两者的 deep strict 都是 exit 0，valid on disk，satisfies its Designated Requirement。
- `spctl --assess --type execute` 仅供参考：两者都是 `rejected`，exit 3。Apple Development 签名没有公证，这是预期结果，不作判定依据。
- 哈希对应（[signed-a/record.json](signed-a/record.json)、[signed-b/record.json](signed-b/record.json)）：200 个文件不变，4 个签名的 Mach-O 改变，新增 `_CodeSignature/CodeResources`（A、B 相同，`0b307b77…e7`），没有删除，`explained=true`。
- 交叉 DR：A 满足 DR(B)，B 满足 DR(A)，exit 0。
- bundle 全文件 SHA-256 清单：[signed-a/bundle-sha256.txt](signed-a/bundle-sha256.txt)（205 行，清单 SHA `dbd53ad7…f5897`）、[signed-b/bundle-sha256.txt](signed-b/bundle-sha256.txt)（`e778d0fa…0ab4`）。签名后主程序 A 为 `e2a6b7c2…468a`，B 为 `d925c55c…d75e`（[signed-key-hashes.txt](signed-key-hashes.txt)）。
- 签名全程没有出现钥匙串或信任提示，90 s 看门狗未触发。

## 给原生复核

- 签名 bundle：`/Users/nineofour/Durio-artifacts/2026-11-10/final-048ea270/signed/a/durio.app` 和 `…/signed/b/durio.app`，都没有启动过。启动前请复核上表的 CDHash。外层 DR 与 60014fae 相同，钥匙串条目的 ACL 理论上可以沿用。
- 待原生复核的项：[计划行显示](../plan-row-stale-2026-11-10/README.md)「原生复核步骤」1–4，以及 [62 卡片布局](../review-card-layout-2026-11-09/README.md)（config.txt 状态成句、按钮不拆字）。
- 遗留：`final-048ea270/target-b`（B 的独立 target）没有删除。
