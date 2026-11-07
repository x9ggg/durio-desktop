# 无数据区独占权时的启动诊断

最终产品 `bf9015da753424f5e53476bfb003e4c6621b5cde`，tree `67d838e0b56917f764339135063a3bfb4d529a30`。包含票 62 的产品 `c627f2c1296c06964cd9ec4415cc3ed97a3e1531` 和档案 `b8daa5b6be752d69243540d2c70863502b0858ce`。合入档案前后各自的产品字节一致。[合入身份](archive-merge-identity.txt)

首启数据区获取失败或二次转交失败时，显示专用启动诊断窗口、具体原因和原有退出入口。诊断窗口采用非持久 WebView，失败实例没有 Host 或 AppDataArea。导出读取内存中的当次失败和版本，标记 `logsAvailable: false`。所选目的路径若指向数据区则拒绝，检查路径解析时不打开数据区内文件。仍经系统保存面板选择新文件，原子发布且不覆盖。成功转交继续直接退出，已持锁导出继续使用原有日志。

## 组合验证

- [定向 5 项](targeted-green-1/receipt.json)通过，覆盖真实数据区路径错误、诊断导出范围、目的别名拒绝、真实 Unix socket 拒绝后原实例数据及锁保持、成功转交和已持锁导出。新导出来源在旧代码没有可运行入口，先写回归后实现，未把缺 API 当作业务 RED。
- 诊断实现 `e900ec295b8a23bd971882ce5700ae39ef6bc18a` 的[正常 hook](normal-hook-1/binding.json)通过。静态扫描发现 `setup` 从旧 CC 11 增至 12，完整覆盖也无法满足 CRAP 小于 10。随后抽出一个共用 `setup_window`，两个函数的 CC 均为 6。
- [最终正常 hook](normal-hook-2/binding.json)通过，前端 416、Gateway 48、夹具 135、Rust 1072 通过及 26 ignored，0 失败。实际 Desktop 和 Supervisor 的链接库及来源已绑定。共享构建窗口于 2026-11-07T18:49:12Z 释放。
- 首次准备命令中 zsh 的特殊变量 `path` 改写了该 shell 的 PATH，停止在合入及 Cargo 前。[失败输出](pre-merge-first.stderr.txt)与空的首次摘要文件保留。首个静态质量命令因独立工具根未物化源码而没有输入，保留在 [quality](quality/)。第二次使用逐文件摘要相同的副本。

## 质量范围

最终正常 hook 只在实际 Desktop 测试编译追加 `-C instrument-coverage`。八份 profile、实际测试二进制的 APFS 副本及旧 `e900ec2` 测试二进制均已记录摘要。用既有运行导出 [LLVM LCOV](coverage/desktop.lcov.info)，未另跑测试。源摘要和 [Crapper 明细](coverage/crap.edn)与该候选绑定。

| 函数 | Unit 行覆盖 | 实测 CRAP |
| --- | ---: | ---: |
| `export_bundle` | 100% | 9.0 |
| `header` | 84.2105% | 6.1417 |
| `outside_data_directory` | 96% | 6.0023 |
| `Recent::read_logs` | 100% | 5.0 |
| `failed_startup` | 0% | 6.0 |
| `setup`／`setup_window` | 0% | 各 42.0 |
| `claim_instance` | 0% | 20.0 |
| `export_diagnostics` | 0% | 30.0 |

单测没有执行 Tauri 回调。后三行仍超过 unit 指标，等待最终原生壳同次覆盖并映射回实际产品行。 `failed_startup` 的 CC 为 2，0% 时即为最坏上界 6.0。 [Dryer](coverage/dry.edn)在四个本轮 Rust 文件中仅命中既有 `toolchain_status` 和 `model_settings`，rank 1.0，相关函数未修改。未执行新增变异扫描。

74 保持 open。原生诊断窗、系统保存面板、51／63 长 IPC 及稳定签名验收依实际候选执行。 [无凭证原生核验条件](../APP-BUNDLE.md#无数据区独占权时的启动诊断)
