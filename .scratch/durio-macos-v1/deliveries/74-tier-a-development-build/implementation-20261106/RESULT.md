# 74 独立资源切片

当前分支 `codex/p1-74-tier-a`，已正常合入集成 `a6b1f45d`；本报告先记录独立切片，不表示票74或P1完成。

## 已实现

- `scripts/tier-a/runtime-lock.json` 固定官方 Node 26.13.0、Codex 0.166.0 arm64 archive与提取文件SHA、来源和许可；不以 `--version` 替代来源完整性。Codex保留原字节及npm vendor布局，voice不入包，不启用Codex Provider。
- Gateway由esbuild 0.28.2真正构建ESM，Pi 1.4.0版本/adapter metadata与相对runtime assets随包；Photon/QuickJS/Jiti显式保留，唯一arm64 Pi-tui `.node`准备放Frameworks，许可清单入包。`gateway-artifact-audit.json`保留公开来源与许可差异说明。
- staging校验完整清单与精确摘要，拒绝缺失、篡改、未列资产、非法manifest/路径、非arm64监督器、复用输出或输出嵌入源目录（含既有父目录symlink alias）；原子发布失败清理半成品，保留首个错误和清理失败路径，不覆盖竞态出现的他人目标。
- Monaco五类worker、xterm/CSS、Geist Mono/OFL、系统UI字体、同源CSP、五类usage description和最小host/Node entitlements落源码。未执行签名。

## 验证

| 对象 | 结果与依据 |
| --- | --- |
| Node行为 | 原18项通过；追加父目录alias回归后stage 8项通过，见 `checks/output-alias-green/`。当前合入后的完整files-scope基线见 `quality/mutation-download-review.json` 的 `baselineByScope.files`，原始Node收据见 `checks/resources-downloads-frozen-green/`。生产main经真实Unix socket握手并完成一次合成Pi Turn，仅一次Responses请求、八个宿主工具、隔离HOME无配置落盘。 |
| 下载/安装/清理 | 本机HTTP子进程+真实curl/tar；覆盖HTTP失败、截断、归档/文件摘要不符、无效tar、许可rename、替换/清理权限错误与修复重试、离线缓存。生产CLI无catalog覆盖参数，默认curl仅HTTPS；没有为夹具生成证书。 |
| RED/首次失败 | `checks/runtime-integrity-red/`、`gateway-bundle-red/`、`download-cleanup-red/`；首次SOURCE_CHANGED、工具baseline/overlay无效轮次未删除，见LOG。清理覆盖原错误与output父目录alias缺口均已RED→GREEN；alias用只读自有夹具在复制前有限失败，不声称无限递归。 |
| 质量 | Crapper最大7.8；Dryer无>=0.8重复。67个实际变异点严格复核为62有效K+5 INVALID_BUILD；无当前未覆盖点、存活、timeout或invalid driver。`quality/mutation-download-review.json`及 `download-comparisons/`。路径修复另以实际Mutator复核5点均有效K，路径函数100%覆盖/CRAP4与2；`mutation-alias-review.json` 与 `scope-applicability-alias.json`限定旧证据的复用范围。 |
| 静态native依赖 | `checks/native-static-dependencies/`：固定Node/Codex/Pi-tui `.node`只见系统framework/dylib，不代表签名或加载冒烟。 |
| 监督器 | `checks/supervisor-build/`纯编译通过，实际从本树重编protocol与supervisor；`supervisor-artifact-binding.json`绑定包URI/profile/features、二进制路径与SHA，不以mtime判定。 |
| 前端/unsigned staging | 固定Node26.13.0重建通过：`checks/frontend-fixed-node-build/`；真实监督器及300文件unsigned staging/逐文件校验通过：`checks/unsigned-staging/`、`checks/unsigned-resource-verify/`、`unsigned-resource-binding.json`。alias修复后再次精确校验通过（`unsigned-resource-verify-after-alias/`）。正常提交hook尚待执行，不把静态资源候选写作Tier A验收。 |

## 构建接缝

```sh
pnpm sidecars:fetch
pnpm gateway:build NEW_GATEWAY_DIRECTORY
pnpm --filter @durio/desktop build
pnpm tier-a:stage --target aarch64-apple-darwin --gateway NEW_GATEWAY_DIRECTORY --supervisor ACTUAL_SUPERVISOR_BINARY --output NEW_RESOURCE_DIRECTORY
pnpm tier-a:stage --verify NEW_RESOURCE_DIRECTORY
```

以上构建工具必须使用本树固定Node；staging输出 `tauri.tier-a.json`、完整资源摘要与来源，供后续具体候选的Tauri构建/签名使用，不执行签名命令。输出必须是新目录。

## 保留范围

整票仍等待73最终接线，以及Host资源定位、五步启动/74-A首次四次握手预算、单实例聚焦/诊断、真实Tier A构建与当次专项授权。尚未启动.app，未触真实默认 `app.durio.desktop.dev` data/cache、Keychain或TCC，不关闭74/47/76。字体/worker实际WebView行为、稳定签名重建与凭证/TCC保持由最终具体候选验证。
