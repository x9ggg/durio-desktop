# 票 74 资源评审修复记录

## 工作树与固定依赖

- 按协调简报、票 74、领域决议和项目检查约定，从 `9be731f64c6a071ef3530f75191894a29190d11c` 新建 `codex/p1-review-fix74-assets`。首次用显式 restore 物化 index 时短暂检出历史档案，随即在本树以 `git sparse-checkout reapply` 恢复到约 6.1 MiB 源树，仅保留产品、文档、责任票和当前交付路径。
- 校验新树与 INT 的 lock、workspace 及包声明字节一致。从同锁树克隆私有 pnpm 依赖，核对 607 条依赖链接的解析位置均在本树。Node 的 clone 与 EXCL 组合返回 ENOSYS，改用直接 APFS clonefile 调用取得 10 个锁定运行时文件。固定 Node 为 26.13.0，pnpm 12.16.1，Pi 1.4.0，全部运行时文件通过现有 lock 校验。生产资源来源复用既有缓存，安装回归使用合成 catalog 和本机 transport。

## RED、GREEN 与质量

- 通过真实 staging／verify 入口先保存 [3 项 RED](raw/stage-red/receipt.json)。引入固定布局的必需条目并复用前端资产校验，随后原有完整候选、路径和摘要用例与新增回归共 [11 项通过](raw/stage-green/receipt.json)。
- 在当前 runtimeInstall fixture 先建立有效归档缓存，再分别将旧 NOTICE 下载路径及 provenance 路径链接到相邻合成文件。[2 项 RED](raw/runtime-red/receipt.json) 均读回旧实现改写的字节。复用归档安装的临时目录与首错清理规则，下载验证和 provenance 序列化都移入独有临时目录后 rename。调整原 NOTICE 失败用例检查实际目录清理结果。
- 用固定 Node 与真实 esbuild、loopback curl／tar 运行 [24 项资源测试和 LCOV](raw/resources-green/receipt.json)。[类型检查](raw/typecheck/receipt.json) 同时覆盖工作区与 Tier A TS。Crapper 使用这次 LCOV，最高 5.1。Dryer 以 0.8 为阈值检查 Tier A 及字体接线，零候选。
- Mutator 用两组测试覆盖改动函数的 14 个自动点。驱动仅在工具隔离 worker 中物化小型 TS fixture，保存每次原始输出、变异源码与收据。工具未生成写入路径替换类变异，因此另在两个隔离副本回退旧 NOTICE 路径和 provenance 直接写入。初次手工版本触发预热失败，两个比较记录为 INVALID。修正手工变异以保留预热后，两者都命中原符号链接断言。自动 14 个与手工 2 个均经 [项目比较](raw/mutation-review.json) 得 KILLED。

## 正常提交和协调档案

- 收到独占 Rust 窗口后，对完整共享 Cargo target 执行 `lsof -nP +D`，Rust／native 进程及句柄均为空。首个预检脚本在 zsh 的只读变量 `status` 赋值时退出，git commit 尚未调用。[预检原件](raw/normal-hook-1/launch-error.txt)
- 更正变量后，唯一实际正常产品提交 hook 使用固定 Node、短 TMPDIR、jobs 2、incremental 0、Rust threads 4，完整 `pnpm check` exit 0。暂存 tree 等于产品 commit tree。产物绑定辅助命令最初读了本次预检未生成的 patch，随后核对上一预检同一暂存 tree 的 patch 与实际提交差异字节完全一致。全部实际 Rust 测试二进制及 dep-info SHA 已在释放前记录。[完整绑定](raw/normal-hook-2/binding.json)
- 检查结束和哈希完成后两次确认共享 target 无句柄，也无 Rust／native 进程，随后交还窗口。无活动句柄后清理本次独有 TMPDIR 的合成夹具残留。原始 hook 输出、测试收据、变异与启动失败均在当前交付归档。
- 比较 `a4784e9e66010d5f67acf2ae49d66a06f3faa7d4` 与实施基点，确认只有 `.scratch` 变更后合入。再次确认非档案字节与受测产品提交一致，正常文档 hook PASS。票 74 仅追加资源切片修复与范围，整票继续 open。[静态合并记录](raw/coordinator-archive/)
