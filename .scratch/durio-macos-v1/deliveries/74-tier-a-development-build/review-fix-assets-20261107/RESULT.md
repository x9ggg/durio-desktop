# 票 74 资源切片评审修复

从 `9be731f64c6a071ef3530f75191894a29190d11c` 实施 [Standards 9–10](../../p1-coordinator/review-7dfd-20261107/standards.md)。产品提交 `16a6f9f7b8960ff6e5da0f59852d4c9b1e3bde90`，tree `23d7ba8ef4fb7ff1ebd14cf6a7d043340bafeab4`。

- 校验要求清单覆盖 Tier A 固定布局的必需资源，包含 Node、Codex 和许可、Gateway ESM 入口与 Pi 原生模块、独立监督器和前端。前端入口、固定字体及许可、Monaco workers 沿用同一校验。Gateway 输入缺少已声明的 ESM 入口时，staging 在复制前失败。schema 1 和逐文件摘要、未列文件检查沿用。
- NOTICE 下载在独有临时目录中完成并核对摘要，以同目录树内的 rename 发布。provenance 同样从独有临时目录发布，替换旧 symlink 本身。失败清理保留首个错误，缓存有效时仍可离线复用。

| 验证 | 结果与原始材料 |
| --- | --- |
| 资源校验 RED | 3 项命中。manifest-only 与缺少 Gateway 入口的输入都打印校验通过；候选同时删除入口和清单条目也被旧实现接受。[TAP](raw/stage-red/stdout.txt) |
| 安装边界 RED | 2 项命中。两个受控 loopback 夹具都读回相邻合成文件已被覆盖的实际字节。[TAP](raw/runtime-red/stdout.txt) |
| Node GREEN | staging 11 项通过；最终 Tier A 全部 24 项通过，完整候选正控经真实 Gateway 构建和同一校验入口。[staging](raw/stage-green/receipt.json)、[Tier A](raw/resources-green/receipt.json)、[类型检查](raw/typecheck/receipt.json) |
| 质量 | 修改文件 Crapper 最高 5.1，Dryer 无相似度 ≥0.8 候选。14 个自动变异和 2 个手工旧写入路径回退均经项目 compare 判 KILLED。初版两条手工变异在夹具准备阶段先失败，原样计 INVALID。[覆盖率](raw/resources-green.lcov.info)、[Crapper](raw/crapper.stdout.txt)、[Dryer](raw/dryer.stdout.txt)、[逐项比较](raw/mutation-review.json) |
| 正常产品提交 hook | 完整 `pnpm check` PASS。前端 402、Gateway 48、脚本夹具 130，Rust 982 passed／25 ignored，全部 0 failed。实际桌面测试二进制 SHA-256 为 `b8269782a670189ddf03dd13649d581ed24a61d3ba7b826bd5ec9a840a8eaec4`。[原始输出](raw/normal-hook-2/stderr.txt)、[绑定](raw/normal-hook-2/binding.json) |
| 协调档案同步 | 静态合入 `a4784e9e66010d5f67acf2ae49d66a06f3faa7d4`，合并提交 `187ac553395950237ae6e39f192b5f05d1abd6b4` 的非档案内容与受测产品提交一致。正常文档 hook PASS。[记录](raw/coordinator-archive/commit.stderr.txt) |

以上结果覆盖已交资源切片，待协调者整合和受影响复审。票 74 保持 open，Host 五步启动、74-A 首次 Gateway 握手预算、单实例聚焦、诊断及具体 Tier A 候选仍待完成。稳定签名重建及真实 Keychain／TCC 验收按具体候选和当次授权执行。

[操作记录](LOG.md)
