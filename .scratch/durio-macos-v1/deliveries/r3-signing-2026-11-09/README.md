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
