# R3 签名：在步骤 1 停止（2026-11-09 14:55 +0800）

授权：用户原话「授权 R3，开始签名」，只含 R3。K2、T1、R7、R1、R2 均未授权，也未执行。

## 结论

**本机没有「Durio Dev」代码签名身份，按停止条件「证书缺失」停下。** 没有签名任何对象，没有构建 B，没有新建或导入证书，也没有出现系统提示。

## 只读核对（原始输出见 [identity-check.txt](identity-check.txt)）

- `security find-identity -v -p codesigning` 列出 2 个有效身份，都是 `Apple Development: …`，指纹分别为 `76AB2DB7…3376D` 和 `97D3EFB6…1FA23`。没有任何名为 Durio Dev 的身份。
- 不加 `-v` 时同样只有这 2 个，所以也不存在失效或不受信任的 Durio Dev 身份。
- 用户钥匙串搜索列表里只有 `/Users/nineofour/Library/Keychains/login.keychain-db`。
- `security find-certificate -a -c "Durio Dev"` 匹配 0 条，按名称连证书本身都没有。

只用了列名称、指纹和数量的命令，没有 dump、export，也没有读取私钥。

## 未执行的步骤

- 步骤 2（核对冻结 A）到步骤 5 都没有做。冻结 A `…/native-artifacts/dnf1109/a/durio.app.frozen-unsigned` 未动，`/private/tmp/dnf1109` 当前仍在。
- 已确认的签名接缝备查（来自 A 的源码 `src/apps/desktop/src-tauri/entitlements/`）：外层使用 `host.plist`，内容为空 dict；Node 使用 `node.plist`，只有 `com.apple.security.cs.allow-jit`，identifier 为 `app.durio.desktop.dev.node`；Pi `.node` 和 `durio-supervisor` 不带 entitlements；Codex 保留来源签名。

## 恢复 R3 需要的决定

二选一，都需要用户单独决定：

1. 用户指出 Durio Dev 实际放在哪个钥匙串文件里（它可能不在当前搜索列表中），由用户自己把该钥匙串加入搜索列表后再重跑步骤 1。
2. 另行授权「在指定钥匙串新建 Durio Dev 自签名代码签名证书及私钥」，这是票 74 §6 所说的独立动作，不属于 R3。

不能改用现有的 `Apple Development` 身份代替：R3 和 B4 指定的身份是 Durio Dev。

## 续：新建证书在导入步骤被权限系统拒绝（14:58–15:00）

协调者转达的用户授权原文是「新建 Durio Dev（推荐）」。执行情况如下：

1. 再次核对，`find-certificate -c "Durio Dev"` 返回 0。
2. 在私有临时目录（0700）里用 `/usr/bin/openssl`（LibreSSL 3.3.6）生成了 RSA-2048 密钥和自签证书：CN=Durio Dev，EKU 只有 codeSigning（critical），keyUsage 为 digitalSignature，有效期 3650 天。随后打包成 p12，口令是一次性随机值，没有写进日志。
3. `security import … -k login.keychain-db -T /usr/bin/codesign` 在执行前被 Claude Code 的 auto mode 权限分类器拒绝，原因是 `[Unauthorized Persistence]`。按规则没有绕过。
4. 拒绝后核对，`find-certificate -c "Durio Dev"` 仍为 0，登录钥匙串没有任何变化。
5. 这张证书没有导入，私钥也就作废了。已用 `rm -P` 删除整个临时目录（密钥、证书、p12、配置），并回验目录已不存在。这张作废证书的公钥 PEM 和指纹没有保留在证据里，避免和以后真正导入的证书混淆。

没有出现钥匙串或信任提示，也没有改信任设置、导出或读取私钥。签名 A/B 仍未开始。

**恢复方式：** 需要用户本人在 Claude Code 的权限设置里放行这一次 `security import`（导入登录钥匙串），或者由用户在自己的终端里执行导入。之后从新建证书开始重做，生成新的密钥对。

## 续 2：用户自建证书后签 A，外层签名被包布局挡住（15:05–15:10）

### 身份

用户在自己的终端运行 `create-durio-dev-cert.sh`，把证书导入了登录钥匙串。

- SHA-1：`EFC2B5B7F91074669E864535CF3863AA27F75C2A`
- SHA-256：`2489739C09A574FA946CD26F6E0224022330C2ACE3DDDC16BD78AA627A1FFD1B`
- 位置：`/Users/nineofour/Library/Keychains/login.keychain-db`
- 证书：CN=Durio Dev，RSA-2048，EKU 为 codeSigning，有效期到 2036-11-06。

公钥证书和指纹见 [durio-dev-cert.pem](durio-dev-cert.pem)、[durio-dev-cert.txt](durio-dev-cert.txt)。

`find-identity -p codesigning` 不带 `-v` 时列出这个身份，状态为 `CSSMERR_TP_NOT_TRUSTED`，原文见 [identity-check-after-import.txt](identity-check-after-import.txt)。没有添加信任。

### A 的核对与克隆

- 冻结的 A 有 204 个文件，与 `a-binding.json`（SHA `fb6075ce…82d6`）逐文件一致。
- 用 APFS 克隆到 `/Users/nineofour/Documents/Durio-handoffs/2026-11-09/native-artifacts/signed/a/durio.app`。克隆副本再核对一次，204 个文件一致，然后才恢复 `.app` 后缀。冻结原件没有动。

### 签名（[sign.sh](sign.sh)，日志 [a/sign.log](a/sign.log)）

所有调用都是 `codesign --force --timestamp=none -s EFC2…`，不加 hardened runtime。entitlements 文件的 SHA 与 source-binding 一致：`host.plist` 为 `55a9c3db…`，`node.plist` 为 `b43515a8…`。签名顺序和结果：

| 对象 | Identifier | CDHash | entitlements | `verify --strict` |
| --- | --- | --- | --- | --- |
| `Contents/Frameworks/durio/pi-tui/darwin-platform.node` | `darwin-platform` | `5bba5141adb0e1d9a4bb77fc82775a1d1136234a` | 无 | valid，满足 DR |
| `Contents/MacOS/durio-supervisor` | `durio-supervisor` | `f020bbd49d335351e94cd95d80a51ec018dbcfd8` | 无 | valid，满足 DR |
| `Contents/Helpers/node` | `app.durio.desktop.dev.node` | `43f8903815f88b452e07a6ca019df357b9ea38e6` | 只有 allow-jit | valid，满足 DR |
| 外层 `durio.app` | — | — | `host.plist` | **签名失败** |

三个内层对象的 DR 原文是同一形式，只是 identifier 不同：

```
identifier "<id>" and certificate leaf = H"efc2b5b7f91074669e864535cf3863aa27f75c2a"
```

证书不受信任并没有让 `verify --strict` 报错，DR 和签名完整性都正常，详见 [a/inner-signatures.txt](a/inner-signatures.txt)、[a/inner-verify.txt](a/inner-verify.txt)。整个过程没有出现钥匙串或信任提示，90 秒看门狗一次也没有触发。

### 外层签名失败

报错原文：

```
durio.app: code object is not signed at all
In subcomponent: …/Contents/Helpers/codex/vendor/aarch64-apple-darwin/codex-package.json
```

原因：codesign 把 `Contents/Helpers` 当作只能放代码的目录，但 `scripts/tier-a/stage.ts:55,241` 把 Codex 的 npm 布局整树放进了 `Contents/Helpers/codex/`。其中有 5 个非 Mach-O 文件：`LICENSE`、`NOTICE`、`RIPGREP-LICENSE-MIT`、`package.json`、`vendor/aarch64-apple-darwin/codex-package.json`。这是产品资源布局的问题，换签名参数解决不了。按规则不用 `--deep`，也不手动挪文件，在这里停下。

### 当前 A 克隆的状态（[a/partial-hash-map.json](a/partial-hash-map.json)）

- 201 个文件与冻结记录一致。
- 3 个文件改变，正好是上表中已签名的三个内层对象。
- 没有新增或删除文件。主程序 `durio-desktop` 仍是 linker 的 adhoc 签名，外层还没有 `_CodeSignature`。

这个克隆是半成品，不能交给 K2/T1 使用。B 没有构建：B 用的是同一布局，会在同一处失败。

### 需要协调者裁定

要改 Tier A 的产品布局，二选一：

1. 把 Codex 的非代码文件移出 `Helpers`，例如放到 `Contents/Resources/durio/codex/`，二进制留在 `Helpers`。Codex 的启动方式和 vendor 相对路径要一起核对。
2. 把整个 Codex 树移到 `Contents/Resources`。

无论选哪个，都要按 TDD 修改 `stage.ts` 和对应测试，再走 hook 并重新冻结 A，然后才能继续 R3。

## 续 3：新候选 ccd84d80 上重做 R3，完成（16:13–17:05）

Codex 布局修复已经整合，INT 和本树都在 `ccd84d80c835ad338d51fd47684688c57b7ada52`（tree `4db7fa4a…`，clean）。现在 Codex 的 Mach-O 留在 `Helpers`，非代码文件移到 `Resources/durio/codex`，`Helpers/codex/vendor/aarch64-apple-darwin/codex-package.json` 是一个指向 Resources 的相对符号链接。

上一节在 dnf1109 上半签的 `signed/a/durio.app` 已作废，不要使用。

### 普通 hook 与 A 的冻结

- **hook**：在本树独立 `./target` 里经 `lockf heavy.lock` 跑 `pnpm check`，带 `CARGO_INCREMENTAL=0`，exit 0；Desktop 单测 990 passed／22 ignored。证据在 [../../../checks/r3-signing/01-ordinary-hook/](../../../checks/r3-signing/01-ordinary-hook/)，`hook-binding.json` 的 SHA 为 `02f4f764…6b94`。
- **保留的二进制**：supervisor `c4662d5a…636c`，Desktop 单测二进制 `804b69d1…71fe`。都用 APFS 克隆保存在 `/private/tmp/r3hook/` 和 `native-artifacts/r3-ccd84d80/hook/`。
- **构建 A**：参数文件 [params-a.json](params-a.json)，依次跑 `guard.py bind`、`prepare.py`、`preflight build`，然后经锁跑 `pipeline.py` 的 frontend、gateway、stage、bundle-a（`--no-sign --no-binary-patching`）。证据在 [build-a/](build-a/)。
- **冻结 A**：`native-artifacts/r3-ccd84d80/a/durio.app.frozen-unsigned`，绑定文件 `r3-ccd84d80/a-binding.json`（SHA `fc03e6b2…2d85`）。共 204 个文件加 1 个符号链接；冻结副本与签名用克隆都复核一致。dnf1109 的旧 A 没有动。

### 重建 B

- **参数**：[params-b.json](params-b.json) 与 A 只差 base（`/private/tmp/r3b`）和 targetDir（全新的 `target-b`，从零编译）。B 从同一个 commit 重新 archive，前端、Gateway 和 staging 都重新生成。
- **空间不足一次**：第一次跑 bundle-a 时可用空间是 7.96 GiB，被 pipeline 的 8 GiB 门槛拒绝。我清空了本树自己的 `./target`（3 GiB；hook 产物已经克隆保存），可用空间回到 10 GiB，然后只重跑 bundle-a。证据在 [build-b/](build-b/)。
- **产品输入与 A 一致**：
  - `source-binding.productSha256` 的 337 个产品文件完全相同。
  - `frontend.json` 与 `gateway-build.json` 逐字节相同。
  - staging 中只有 `tauri.tier-a.json` 不同，它里面写着 base 的绝对路径；`resource-manifest.json` 里唯一的差异也是这个文件的哈希。
- **冻结 B**：`native-artifacts/r3-ccd84d80/b/durio.app.frozen-unsigned`，绑定文件 `b-binding.json`（`5e0cfcfc…`）。204 个文件中只有 `Contents/MacOS/durio-desktop` 和 A 不同（A 为 `faa17cb1…`，B 为 `da15da68…`），原因是重新编译以及源码路径不同。

### 签名（[sign.sh](sign.sh)，`-s EFC2B5B7F91074669E864535CF3863AA27F75C2A`，`--timestamp=none`，不加 hardened runtime）

签名顺序是 Pi `.node`、supervisor、Node、外层 `.app`。A 和 B 用的是同一份 entitlements，SHA 与源码一致：`host.plist` 为 `55a9c3db…`，`node.plist` 为 `b43515a8…`。

| 对象 | Identifier | A 的 CDHash | B 的 CDHash | entitlements |
| --- | --- | --- | --- | --- |
| `Frameworks/durio/pi-tui/darwin-platform.node` | `darwin-platform` | `5bba5141adb0e1d9a4bb77fc82775a1d1136234a` | 与 A 相同 | 无 |
| `MacOS/durio-supervisor` | `durio-supervisor` | `df5d47f59c43e8ddabf8ab7b5aa6784d5ccaad8a` | 与 A 相同 | 无 |
| `Helpers/node` | `app.durio.desktop.dev.node` | `43f8903815f88b452e07a6ca019df357b9ea38e6` | 与 A 相同 | `com.apple.security.cs.allow-jit` |
| 外层 `.app`（主程序 `durio-desktop`） | `app.durio.desktop.dev` | `65eddd3ba9a75801e87c30db8b5b8fb31ee74d2b` | `5b1805a450e3c6c36591878f8ce8cd8ef38c55a9` | 空 dict（`host.plist`） |

- **DR 原文**：所有对象都是同一形式，以证书 leaf 为锚点。外层的 DR 为：

  ```
  identifier "app.durio.desktop.dev" and certificate leaf = H"efc2b5b7f91074669e864535cf3863aa27f75c2a"
  ```

  内层对象只是把 identifier 换成表中的值。
- **Codex**：三个 Mach-O 保留 OpenAI 的原签名（Team `2DC432GLL2`），各自 `verify --strict` 都是 0。
- **verify 结果**：A、B 的 `codesign --verify --deep --strict -v` 都是 exit 0，输出为 valid on disk，并满足 DR。证书不受信任（`CSSMERR_TP_NOT_TRUSTED`）没有影响 verify，也没有影响 DR。
- **交叉核对**：A 满足 B 的 DR，B 也满足 A 的 DR，结果为 explicit requirement satisfied，见 [cross-dr.txt](cross-dr.txt)。这说明对稳定身份来说，A 和 B 可以互相替换。
- **提示**：整个过程没有出现钥匙串或信任提示，90 秒看门狗没有触发。

### 签名前后的哈希对应

记录在 [signed-a/record.json](signed-a/record.json) 和 [signed-b/record.json](signed-b/record.json)，由 [record.py](record.py) 生成。A、B 的情况相同：

- 200 个文件与冻结时的绑定一致。
- 4 个文件改变，正好是 4 个被签的 Mach-O：Pi `.node`、supervisor、Node、主程序。
- 新增 1 个文件 `Contents/_CodeSignature/CodeResources`，A 和 B 的这个文件相同（`1ed83411…`）。
- 没有删除文件，符号链接不变，`explained=true`。
- 签名后主程序的 SHA 见 [signed-key-hashes.txt](signed-key-hashes.txt)。

### B1–B4

| 项 | A | B |
| --- | --- | --- |
| B1 commit／tree | `ccd84d80c835ad338d51fd47684688c57b7ada52`／`4db7fa4a659701a27898e4768f100097fc64efdb` | 同左（重新 archive，全新 target） |
| B2 签名后的 `.app` | `/Users/nineofour/Documents/Durio-handoffs/2026-11-09/native-artifacts/signed/ccd84d80/a/durio.app` | `…/signed/ccd84d80/b/durio.app` |
| B3 主程序与全清单 | 未签 `faa17cb1…`；签后 `a2f88180…`；清单为 `a-binding.json`＋`signed-a/record.json` | 未签 `da15da68…`；签后 `c83b5568…`；清单为 `b-binding.json`＋`signed-b/record.json` |
| B3 随包版本 | Node v26.13.0、Codex 0.166.0、Pi SDK `@earendil-works/pi-coding-agent` 1.4.0、Gateway adapter 0.1.0 | 同左 |
| B4 签名身份 | Durio Dev，SHA-1 `EFC2B5B7F91074669E864535CF3863AA27F75C2A`，SHA-256 `2489739C…1FFD1B`，`login.keychain-db`，不受信任；DR 见上 | 同左 |

### 给 K2/T1 的用法与注意

- **使用对象**：两个已签 bundle 都在 `native-artifacts/signed/ccd84d80/{a,b}/durio.app`。它们的 identifier 都是 `app.durio.desktop.dev`，DR 相同，可以互相满足。两者都还没有启动过。
- **启动前**：先复核本表中的 CDHash，或者重跑 `record.py`。本轮没有为 A/B 写数据区 override，启动会进入默认 `.dev` 数据区。这需要 R7 授权，或者另做隔离配置；本轮不处理。
- **冻结副本**：`/private/tmp/r3a`、`/private/tmp/r3b`、`/private/tmp/r3hook` 重启后可能消失。可以作为冻结依据的是 `native-artifacts/r3-ccd84d80/` 下的克隆。
- **待冒烟确认的风险**：OpenJS 原版 Node 带 hardened runtime 标志，重签后不再带。原因是如果加上 runtime，库验证会拒绝加载没有 Team ID 的 Pi `.node`。现在 `allow-jit` 在没有 runtime 的情况下不起作用，这是按 74 接缝的最小做法，需要原生冒烟来确认。
- **已签 bundle 的状态**：签名后的 bundle 恢复了 `.app` 后缀，放在 Documents 下，LaunchServices 可能会登记它们。不要双击，也不要用 `open` 打开，直到 K2/T1 按授权执行。
