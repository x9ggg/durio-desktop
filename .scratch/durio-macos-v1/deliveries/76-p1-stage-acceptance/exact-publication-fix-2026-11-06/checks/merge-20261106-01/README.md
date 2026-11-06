# 76 精确路径发布修复整合

固定来源 `3f7249159447f4f1956fb3ace93569fbc15032a1` 正常合入已通过完整检查的 75／integration 合并候选 `c5b68c019ebaa610bba5b72c79e694c4474c054c`，不移动原来源引用。合并提交 `48a598343a299de321ea6d99014de4a81655e9a4`，tree `d85fbb565704873791f18f7369fcb1e5f188b244`，与启动前固定暂存树一致。无冲突，120 个暂存路径逐一等于 76 来源原字节；全部属于 76 交付计划／归档与责任票，没有产品源码增量。

[source-audit.json](source-audit.json) 记录独立核对：三个行为输入与代码提交、canonical receipt 前后及当前文件 SHA256 一致，canonical 16/16 PASS；20 份旧／新 receipt 的 60 个产物哈希一致，原 RED 8 文件不变，原 12 项测试文件等于 `c71237c9`。既有结果仍适用，没有为合并重跑行为或 Rust 测试。

[merge-result.json](merge-result.json) 与 [pre-commit.txt](pre-commit.txt) 保存正常提交及原生 docs-only hook PASS。维护文档选中 76 责任票；交付归档的 excluded 不作为文档已检查的证据。没有用 evidence runner 包裹提交，没有跳过 hook。

`/bin/link` 精确路径、不替换现有或迟到目标、失败清理和硬链接文件系统限制沿来源不变。Bash 指标及自动变异仍无工具支持，不新增达标主张。76 保持 open、未认领、Blocked by 74, 75；47／76 接受和关闭由用户决定。未执行 R1–R9／S1–S14、真实模型、Keychain、签名、TCC、GUI、默认数据或远端动作。
