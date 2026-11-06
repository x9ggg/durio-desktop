# 76 发布竞态独立核对

固定来源 `c71237c9d3361a22fd0b733a958ce880acd812bf` 的 `plan/evidence-digest.sh`，完整导出未修改。脚本 SHA-256：`6d58d4e4434e55aa976cf56e73f650ecc14fe15007b941fefc5c6ab41a25a7c9`。

真实脚本入口通过合成 `shasum` shim 在哈希期间创建输出目录，或创建指向合成保护目录的输出 symlink。随后脚本第 30 行 `mv -n` 把临时清单移动进该目录，并 exit 0。两条独立场景均返回成功且目标目录新增 `.durio-evidence-digest.*`，与“不覆盖已有输出／并发目标保护”的要求冲突。首个有效断言失败为 `late-directory.test.mjs:30` 的 `LATE_DIRECTORY_MUST_REFUSE_PUBLICATION`；实际副作用 facts 在 stdout 中。

- [原始 receipt](red/receipt.json)：`TEST_FAILED`，目标 2 个均失败，子进程 exit 1，无 signal／timeout／启动错误。
- [原始 stdout](red/stdout.txt) 保留两次脚本 status 0 与目录新增文件；[stderr](red/stderr.txt) 为空。
- [原始 plan](red.plan.json)、[测试](late-directory.test.mjs) 和[固定脚本](evidence-digest.sh) 可直接复验；仅自建临时目录，测试退出时删除其自建目录。

原来源的 12 项通过材料仍有效于它们各自覆盖的场景，未改写；该新增顺序未被原测试覆盖。76 的整票、阶段验收、真实证据与应用数据均未触碰；本轮没有运行 Rust、GUI、模型、Keychain、签名或 TCC。已交协调者安排 fresh implementer，缺陷候选暂不串行接入。
