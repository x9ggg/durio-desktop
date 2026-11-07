# 62 审阅绑定磁盘对象

- 核对固定复审的 Spec 第 3 项和 Standards 第 2 项。集成基线为 `5dd165f25845ebce0b5655cfc04203e685e98bb6`，tree `4e625034a353dc9e36f115931cf36d0dcf101514`。历史 62 sweep 干净，工作树、分支和 stash 中未发现未整合的对象身份修复。建立独立 `codex/p1-review-fix62-object-identity`，用 sparse 规则省去四组已有大档案的重复物化。
- 沿用 `implement-spec`、`ub-mode` 和 `tdd`。从真实 `Review::batches` 和 `Review::diff` 保留展示，然后在同一登记根内用新对象替换同名目录或同字节文件。其余用例覆盖接受后的替换、无身份旧请求及旧库接受历史。
- 界面三处投影先出现真实 [RED](checks/node-red/receipt.json)。把卡片、整批和 Diff 的对象身份送回宿主，10 项轻量 Node 用例 [GREEN](checks/node-green/receipt.json)。[卡片](checks/node-mutant-card-compare.json)和 [Diff](checks/node-mutant-diff-compare.json) 的丢失身份变体分别由真实断言杀死，原源码已复核恢复。静态 dryer 报告的两个既有文案 switch 按不同枚举映射保留。
- 复用 57 的依赖克隆入口，比较工作区包清单和运行时锁文件，固定 Node 及依赖哈希见 [依赖绑定](checks/dependency-binding.json)。宿主首次预检因 awk 表达式解析失败在 Cargo 前停止，保留[局部 stdout](checks/host-red-preflight.txt)和工具返回的[诊断](checks/host-red-preflight-first-diagnostic.txt)。修正预检后进入已分配窗口。
- 宿主第一次实际命中五个业务断言，首次 Tauri build 生成四个 `gen/schemas` 文件，回执为 [SOURCE_CHANGED](checks/host-red/receipt.json)。保存[输入差异](checks/host-red-first-input-delta.json)，仅收窄到稳定源码及构建配置后热复取同五个目标，得到 [TEST_FAILED](checks/host-red-source/receipt.json)。[实际二进制与平台绑定](checks/host-red-source-binding.json)证明两次使用同一来源的桌面产物。窗口已按 [释放记录](checks/host-red-release.txt)交还。
- 复取 RED 后实施宿主修复。身份摘要从提供当前版本的同次无跟随观测派生，接受请求与读回都核对身份和版本。追加身份沿用现有版本 JSON，旧记录原样保留；存在对象无身份的旧接受只作历史。保留确实不存在的旧接受与整批事务。
- 取下一窗口后保存[原补丁与身份](checks/pre-74-wip-identity.txt)，快进到 74 已验证产品 `6196eec0`，无冲突重放 62。首次生成的字段注释让 ts-rs 新增行尾空格，[差异检查](checks/protocol-gen-first-diff-check.txt)检出。将说明移到相邻注释或类型说明，重新生成后产品差异检查通过。
- 组合候选运行五个业务回归、正常单文件持久读回、整批与缺失版本、登记根共八例 [GREEN](checks/host-green/receipt.json)。[实际覆盖](quality/host-llvm-export.json)取自同次执行，修改 Rust 函数报告最高 CRAP 9.0。按用户收窄后的验证要求，使用正常提交 hook 完成必需检查。
- 首 hook 的 TS2741 来自我漏补 `restoreView.test.ts` 的共享 `ReviewFile` 夹具。[首失败](checks/product-hook.stderr.txt)原样保留，补一字段后复用宿主 GREEN。第二次 [正常 hook](checks/product-hook-2.stderr.txt)通过，产生产品 `c627f2c1`。编译器来源与最终提交树见[绑定](checks/product-hook-2-binding.json)。
- 正常测试退出后，`rmdir` 因专用临时根仍有 72 个夹具产物而报告非空，保留该临时根。共享 target 与临时根均无可见占用句柄，18:34:59Z [释放窗口](checks/product-hook-release.txt)。
