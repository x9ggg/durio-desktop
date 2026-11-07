# 51／53／61 首次 Workspace 基线与用户磁盘发布

- 从本地集成 `6d8f9a1adbe089bcd8b172245ecfce961f8cce38`、tree `def438f586324b94b07b4553fc5ec9e2c49128d0` 建立独立稀疏工作树。原产品 `453b7826` 的同目标、异名与正常保存保护仍适用。按锁验证 Node 26.13.0 和 Codex，离线安装锁定依赖，预置空本地 `target` 给现有夹具。共享 Cargo 缓存串行使用，记录实际 rustc 源、二进制及 Platform／Protocol 链接。
- 错误前提是保护 Agent 将要改写的单个目标，就足以保证首次 Workspace 基线读到的是已完成的用户发布。Pi／命令的写入归属和捕获覆盖整个 Workspace，普通保存和另存的落盘跨多个磁盘步骤，文件树也有独立的用户写入入口。另存原来只和同目标探针协调。
- 首份 [夹具失败](checks/01-red/receipt.json) 停在实际编辑器未出现磁盘冲突，尚未进入竞态。保留原件，加入与既有 Save As 用例相同的磁盘核对和事件后取得 [业务 RED](checks/02-red/receipt.json)。真实编辑器在独立登记的嵌套 Workspace 新建 B 后、写入用户字节前停住。父 Workspace 的真实 Pi 捕获 A 的首次基线。随后让 B 保存成功，Node 编辑器采纳新文件并清源草稿，再让 Pi 写 A。整批 Restore 完成后，B 的基线和恢复结果都是空。保留 [实际编译绑定](checks/red-02-binding.json)。
- 编辑器和文件树从同一当前登记获取 Workspace 根路径与目录身份，在同一个 `WriteCoordinator` 登记实际磁盘操作。已登记的重叠发布完成后才开始首次扫描，扫描等待和进行期间的新重叠发布等其退出。等待发生在后台，根目录在等待后重新核对。Pi 在最终编辑器交接后请求扫描，shell 在登记首次批次前请求。停止可取消等待，实际扫描阶段由阻塞任务持有至文件版本核对结束。保存拒绝、失败与结果记录路径按实际退出释放。
- 扫描结束后，既有批次记录和目标交接继续处理交出、执行与 Restore。之后的用户落盘按已有批次来源和版本规则处理。保护范围仍是可说明的文件版本集合，外部进程写入保持票 09 的竞争边界。
- 本工作树先快进至 INT 文档 `4a30d04e`，再以普通双父合并纳入已验证组合 `af5b1966`。合并提交 `26684141` 的产品文件与 `af5b1966` 一致。重放有一个 `host.rs` 邻接冲突，保留 74 的 diagnostics retention 后接入共享协调者。[重放记录](checks/combined-apply.stderr.txt)与[暂存树](checks/combined-freeze.txt)保全。
- 同一暂存树通过 [定向 GREEN](checks/03-green/receipt.json) 与[正常提交检查](checks/normal-hook-binding.json)。提交 `beab473c` 后读回产品树；实际 Desktop、Supervisor 与各自 Platform／Protocol 链接已绑定，测试二进制和 profiles 已在共享缓存窗口内私有复制或保全。
- 从该次检查导出 Rust LCOV，核对改动源文件和 profile 哈希。Crapper 改动函数最高 9.0，Dryer 阈值 0.8 无候选。[覆盖与度量](checks/quality-crapper.txt)

实际测试二进制、监督器和原始 LLVM profiles 保留在隔离证据目录。提交中的哈希与路径绑定可核对它们。 [目录](checks/private-evidence-path.txt) · [清单](checks/private-evidence.sha256)

差异检查报告原始补丁和日志自带的空白，归档保留原件。 [原始诊断](checks/archive-raw-whitespace.txt)
