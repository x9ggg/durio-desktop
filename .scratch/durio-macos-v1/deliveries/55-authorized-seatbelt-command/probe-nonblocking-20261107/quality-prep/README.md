# 本次 scoped 质量：group1 已完成，coverage／crapper 待窗口

候选是 `after-1` 已经通过两项实际 AFTER 的源码／产物；完整计划见 [PLAN.json](PLAN.json)。root 后续授权的 group1 已完成：真实 dryer0.8 无候选、真实 scoped mutator scan 为 0 位点，见 [RESULT](../quality-static-1/RESULT.json)。crapper／coverage 尚未执行。

已静态读取本机三项 0.1.0 CLI 的参数解析与实现，固定 entry／源文件 SHA 到 [tool-sources.json](tool-sources.json)。该文件中的 executed=false 保留建档时状态，实际后续执行状态以 group1 receipt／RESULT 为准，不改写已绑定输入。group1 已用项目 check:evidence 保存 command receipt，源码／工具哈希稳定；PNPM 继续 error，Python 不写 host bytecode，没有修改安装环境。

1. **先跑静态组**：真实 dryer `--threshold 0.8` 比较 `supervisor.rs`、新增 `tests/probe.rs`，并以既有两份 record-failure 资源 helper 为相关对照。保留完整报告，处理影响新增／改动函数的 ≥0.8 项；两端均未改的历史项单列，不扩大本次重构。真实 mutator `--scan --no-coverage --lines 205,...,242` 只盘点当前 `SupervisorHub::probe`。零位点只能记实际零位点／旧 bool retired，不记 K；若有当前位点，再按已验证 61 checker 模式准备真实 worker／编译／两项 exact case／compare，不能拿原普通 AFTER 二进制去测变异源码。
2. **再取新鲜覆盖率与 crapper**：需要 root 另分配 Rust／coverage target 窗口，保护普通 3dc、COV5cfe／2f9f、BEFORE／AFTER binary。仅给真正 `durio_desktop --test` 插桩，普通依赖及已绑定 Supervisor 可复用；已按原字节复制 61 验证过的 9 行 wrapper，当前未执行。用实际新编译 instrumented artifact 绑定源／.d／SHA，再经项目入口运行同两项 exact case，收束后只合并本次新 profraw。LLVM 工具已存在，仅记录本机路径／SHA；不执行安装或 `rustup component add`。
3. **CRAP gate**：`crapper --use-existing-coverage` 只读经核对的本次 LCOV，避免自动 coverage 的工具安装／全量运行。保留全文件输出，但 scoped gate 仅为生产 `SupervisorHub::probe` 和显式新增测试辅助文件中的 8 个函数，必须每行真实 coverage、CRAP < 10；缺失／N/A 不通过。已安装 Rust analyzer 固有地跳过 `mod tests` 的内联函数，因此不对其省略的既有阴性用例声称 CRAP；该行为由真实 AFTER receipt 证明。未改的大函数不在 gate 内。

模板见 [dryer.template.json](dryer.template.json)、[mutator-scan.template.json](mutator-scan.template.json)、[crapper.template.json](crapper.template.json)。LCOV 目标是自身 `target/coverage/probe55-host-only/lcov.info`，使用前须保证 loader 不会混入旧报告。

若真实 mutator 产生位点，其默认 runner 的 timeout 分支会 `killpg(SIGKILL)`，当前不得直接开启这条路径。后续 checker 必须采用已有 61 的真实 CLI／有限夹具／regular worker 入口和时间界限证明模式，绑定当前实际源码、位点、产物及同目标业务诊断，正常结束且零额外信号，再用项目 compare。任何首次 INVALID／SURVIVED 原样留存；不由 generic K 标签、编译失败、timeout、零命中或缺资源 marker 推导 K。若要改变既有工具或时间契约，先交 root 核对，不修改 host toolchain。

已运行真实 dryer／mutator scan；没有运行 crapper、覆盖率构建、mutant worker、full、native 或 commit。可复用 cache 的具体路径、大小估计和窗口前置见 [coverage-cache-budget.json](../quality-static-1/coverage-cache-budget.json)，不复制整个 target。
