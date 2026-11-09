# repair74 Codex 布局：运行时依赖同目录清单，按停止条件回报（2026-11-09）

协调者裁定的方案 1 是「Mach-O 留在 `Contents/Helpers/`，非代码文件全部移到 `Contents/Resources/`」。动手前核查发现，Codex 二进制在运行时会读取与它同处一个包根的 `codex-package.json`。按派单要求在此停下，没有改 `stage.ts` 或测试，也没有制造 RED。原始输出见 [probe.txt](probe.txt)，其中临时目录路径已替换为 `<codex-probe>`、`<sign-probe>`。

## 三个核查问题

1. **宿主或 Gateway 如何启动 Codex。** 本树（INT `4c75dd742`）里没有任何运行时代码启动 Codex。`git grep -il codex` 排除 `.scratch` 和 `docs` 后，只命中 `scripts/tier-a/{stage.ts,stage.test.ts,runtime-lock.json,runtimeAssets.test.ts}` 和 `GLOSSARY.md`。随包内容里也没有 npm 的 JS launcher（`bin/codex.js` 不在 `runtime-lock.json` 中）。所以将来只能直接执行 `vendor/aarch64-apple-darwin/bin/codex`。
2. **运行时是否读取这两个 JSON。**
   - `codex-package.json` **会被读取**。二进制中有 `struct CodexPackageManifest`，以及 `codex-package.json`、`codex-code-mode-host`、`codex-resources`、`codex-path` 这些串。清单内容是 `{"entrypoint":"bin/codex","pathDir":"codex-path","resourcesDir":"codex-resources",…}`。实测时用 `codex sandbox -- sh -c 'echo $PATH; command -v rg'`：清单在场时，Codex 会把 `<包根>/codex-path` 加到子进程 `PATH` 的前面，`rg` 能找到；删掉清单后，`PATH` 里没有 `codex-path`，`command -v rg` 的 exit 为 1。`CODEX_MANAGED_PACKAGE_ROOT` 指向只放了清单的目录时也不生效。
   - 顶层 `package.json` 没有发现运行时依赖的证据，不过也没有专门测试。
3. **相对路径。** 包根是 `vendor/aarch64-apple-darwin/`，下面有 `bin/codex`、`bin/codex-code-mode-host`、`codex-path/rg` 和 `codex-package.json`。包根由可执行文件所在位置的上一级确定。

## 在临时副本上做的 adhoc 签名实验（只签名、不启动 App，用的是玩具 `.app`）

每种布局都执行 `codesign --force -s - --timestamp=none`，再执行 `codesign --verify --deep --strict`。

| 布局 | 外层签名 | `bin/codex` 原签名 | 在已签副本内 `command -v rg` |
| --- | --- | --- | --- |
| base（现状，整棵 npm 树在 Helpers） | 失败，`code object is not signed at all / In subcomponent: …/Helpers/codex/package.json` | — | — |
| moved（纯方案 1，非代码文件全部移到 `Resources/durio/codex/`） | 通过 | 保留，TeamIdentifier=2DC432GLL2 | **找不到**（exit 1） |
| sym（方案 1，Helpers 内另放一个相对符号链接 `codex-package.json`，指向 `../../../../Resources/durio/codex/vendor/aarch64-apple-darwin/codex-package.json`） | 通过 | 保留 | 找到 |
| res（整棵 Codex 树放到 `Resources/durio/codex/`） | 通过 | 保留 | 找到 |

## 待协调者裁定的选项

- **A：方案 1，并在 Helpers 内保留一个指向 Resources 清单的相对符号链接。** 符合 ADR 0003 中「Codex 位于 Helpers、保留原签名」的要求，实测外层可签，`rg` 也可用。代价有三点：
  1. `scripts/tier-a/files.ts` 的 `filesIn`、`inventory` 现在会拒绝非普通文件，staging、清单和 `verifyStaged` 都要增加符号链接支持，并记录链接目标。
  2. Tauri CLI 2.12.4（预编译二进制）在复制 `bundle.macOS.files` 的目录时是否保留符号链接，还没有验证，需要跑一次真实的 `tauri build` 来确认。如果它跟随链接、复制成普通文件，签名会再次失败。
  3. 不变量要改成「Helpers 下只有 Mach-O，以及指向 Resources 的符号链接」。
- **B：整棵 Codex 树移到 `Contents/Resources/durio/codex/`**（R3 原文中的选项 2）。改动最小，大约是 `stagedRuntimePath` 和 `tauriConfig` 各改一行，再加上测试。实测可签，`rg` 可用，原签名保留。代价是偏离 ADR 0003、票 21 和票 32 中「Codex 放入 `Contents/Helpers/`」的决定，需要修订 ADR。另外 Mach-O 在 Resources 里会被当作资源封存，Apple 不建议这样做，将来走 Tier B 或公证时有风险。
- **C：纯方案 1，不保留清单链接。** 外层可签，但 Codex 失去 `codex-path`，工具命令里找不到 `rg`。缺少清单还可能影响其他依赖包根的功能，例如 daemon 和 code-mode-host 的定位，这部分没有验证。补救办法是将来由 Durio 启动 Codex 时自己注入 `PATH`，但目前没有启动代码，而且只能覆盖 `rg`。**不推荐。**

建议选 A。它保持 ADR 不变，但需要先确认 bundler 是否保留符号链接；如果 bundler 不保留，就退到 B，同时修订 ADR。

## 未做

没有改产品代码，没有 RED/GREEN，没有运行 hook 以外的检查，也没有做 crapper、dryer 或 mutator。没有使用 Durio Dev 身份，没有启动 App，没有触碰 INT 和其他 worktree。实验用的临时副本在本会话的 scratchpad 中，不保留。
