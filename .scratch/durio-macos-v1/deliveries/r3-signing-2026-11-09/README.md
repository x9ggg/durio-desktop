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
