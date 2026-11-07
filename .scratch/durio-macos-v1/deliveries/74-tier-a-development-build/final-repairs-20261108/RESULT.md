# 74 · 启动降级、入包来源与日志保留

产品提交 `4b4e0db9665178d3529c825ed0016d114ee3eaf7`，tree `6f9b29e03fb71a47050c2b2044a29c676a4bbbb9`。分支 `codex/p1-repair74-degrade-package-retention`，工作树 `/Users/nineofour/.codex/worktrees/durio-p1-repair74-degrade-package-retention/Durio-desktop`，干净。直接父 `c1d5e72dc4866004564d4f6d440acc72ffa1acfd` 是已通过验证的 #51／#70 组合。`combined-source.sha256` 绑定本组 8 文件，三方重放无冲突。

- 执行监督器控制入口建立失败时，宿主把错误登记为隔离自检失败，并继续注册工作台和启动诊断。既有 Run 可查询，用户文件可保存，新 Run 和 Terminal 继续由隔离门控拒绝。退出只清理实际由本 Hub 打开的监听 socket。原有启动失败的进程收束移至 `fail_run_startup`，复用原清理与诊断。
- `tier-a:stage --verify` 在核对清单和固定运行时后，把 Tauri 配置与同一生成器的预期布局比较。候选配置须指向其生成时的 staging 位置。`Helpers/node` 改指其他二进制时，改写清单无法使其通过。该核验面向签名前资源和构建配置。
- Host 就绪后每小时以每类写锁清理文件 mtime 超过七天的诊断日志，清理时持有应用数据区，维持原轮转与数量规则。测试推进时钟并核对物理归档清除、近期文件保持。

## 验证

- Stage 的真实入口 RED 与 GREEN 分别在 `stage-red/receipt.json`、`stage-green/receipt.json`。旧配置改指另一 Mach-O 并更新清单时实际退出 0。修复后原候选通过，改写候选被拒绝。最终组合有 #51 的协议 TypeScript 字节变化，最终普通 hook 重验同一 Stage 业务。
- Host 的两个原位 RED 见 `host-red/receipt.json` 和 `host-red-binding.json`。`supervisor.sock` 目录造成实际 `Operation not permitted`，长期运行中的旧归档仍留存。保留用例的 RED 中开发 helper 缺失，但 Host 就绪，真实固定 Node/Pi Gateway 已连接。组合 `host-green/receipt.json` 三项通过，含真实构建监督器的自检正控。`host-green-binding-final.json` 记录实际链接。
- 首次普通 hook 在本组测试断言触发 Clippy `cloned_ref_to_slice_refs`。原始 `combined-hook.stderr.txt` 保留。切换至现有切片比较写法后，正式提交的 `combined-hook-2.stderr.txt` 报 `pnpm check` PASS。Rust 1083 通过、26 忽略，桌面 Rust 951 通过、22 忽略。前端 418、Gateway 48、脚本夹具 136 通过。两条 Host 回归、实际监督器正控和 Stage CLI 用例均在这次 hook 通过。
- `combined-hook-binding-final.json` 绑定当次真实 platform 来源、Desktop 与 Supervisor 二进制、原始日志和 8 份 LLVM 数据。`combined-stage-v8-profiles.sha256` 绑定同 hook 的 27 份 Stage V8。导出见 `combined-host.lcov.info` 和 `combined-stage.lcov.info`。
- 同次成功 hook 的 `Host::start_in_account` CC 8、覆盖率 97.7%、CRAP 8.0，`fail_run_startup` CRAP 2.0。日志清理 4.1、`prune` 7.0，Supervisor 变更函数 3.0–4.0，Stage 变更函数 1.0–3.0。全部新增／变更产品函数 CRAP 小于 10。Dryer 0.8 在本组产品文件内无候选。原始表格和哈希见 `combined-crapper-final.txt`、`combined-dryer.txt`、`combined-verification.sha256`。

#74 保持开放，待独立整合、受影响 Spec／Standards 复审和原生候选核验。当前验证使用本机合成数据、内存凭证及固定资源。稳定签名、真实 Keychain／TCC、真实 Provider、默认数据区和原生窗口均留待相应授权与最终候选。
