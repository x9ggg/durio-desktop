# 51 模型身份修复操作记录

- 2026-11-07：确认集成 `1b1cbe7e27cb8ea02ae29dd489fa00053cee2d96` clean；目标分支／工作树不存在后，从该候选创建独立 `codex/p1-fix-51-model-identity`。没有改写 INT 或主工作树。
- 读取 implement-spec、ub-mode、tdd、AGENTS、检查／领域／研究／跟踪约定、GLOSSARY、相关 ADR 与责任票／原始复现。沿用 owner 修复，未读取默认应用 data/cache 或真实凭证。
- APFS clone 本树 node_modules、desktop/gateway 包链接与固定 Node；首次复制 Node 时父目录不存在，建立本树 sidecars 目录后重试成功。路径检查误用了旧 Pi 组织名而报 ENOENT；实际包为 @earendil-works，后续核对正确路径。没有安装或改写共享依赖。
- 在当前真实 bufferView bench 新增原始同 owner／跨 owner 两项模型规划行为；产品源尚未修改，准备保存本轮有效 RED。

- 当前集成真实两项 RED 见 01；单一 generation allocator 后 02 GREEN。Binding 测试首轮因 strip-only 参数属性 INCOMPLETE，使用本地 TypeScript 对实际 Binding 做语法降低后 03-old-model-red-2 为三项有效 RED，04 GREEN。只替换浏览器 Monaco 依赖，不声称原生时序。
- 旧 close snapshot 有效 RED 06、保存后 drop/check 两个等待窗口有效 RED 07。保存完成改为携带采用的 Tab 身份；核对返回实际采用/重载的身份，保留自身重载后的保存成功事实。119 项定向测试通过；适配 snapshot/edited 接口的原测试和真实跨层 fixture，类型首次缺字段等失败原样保留。
- 全前端覆盖率 10 PASS，typecheck 10 PASS。首轮 crapper moved=11.8，提炼每个标签搬运前的模型核对到 carryMove；dryer0.8 无候选。后续重新检查受影响源。

- 12实际工具严格compare为6K/9INVALID/2S，14为7K/8INVALID及Binding2K/1S，16为12K/3INVALID。完整suite变异暴露原等待夹具超时；逐次保留。改为先观察实际入口/意外宿主请求，而不是等待可能永不发生的事件；没有用超时充当RED或K。19完整editor仍1INVALID，原件保留。
- 最终实际工具20使用预先声明17项目标，同scope先行PASS/变异/compare：editor15、Binding3、selection1全部有效K；21手工在完整367范围11/11有效K，恢复PASS。逐项回读源码变化、目标与诊断。当前完整前端18为367/367 PASS，LCOV/CRAP/dryer原件22保留，最高9.6、0.8无候选。
- 集成最新55028e68仅更动README/SYNC，已FF合入本树；只暂存9个本票产品/测试，tree=cfdcaf5eb766a85a5c5bbcbda4d4dd0ce5550ac0。71个coverage输入与当前字节一致。无.rs/Cargo变更。root已确认下一正常hook窗口优先本票，现只静态准备，24保存完整argv及显式环境；尚未运行Cargo/clean/native/hook。

- 静态收尾发现17类型检查早于最后关闭测试的入口断言调整，未冒称其测试输入当前；25-current-typecheck 对当前完整输入另存 PASS。19完整Binding/selection的严格compare也补齐为3K/1K，不依赖外部标签。等待root Rust release期间无Cargo/clean或native。

- 等待资源期间静态核对正常 hook、pinned_node/repo_root 与 Pi gateway 来源；首次含不匹配glob的rg未执行，按目录重试后确认Pi取本树gateway包。准备正常git commit的raw stdout/stderr/argv/tree包装器；--check捕获一个多余右括号，修正后语法通过，未启动commit或Cargo。

- 26进程审计发现12首轮外层终止遗留9个父/9个子；逐PID executable、lstart、cwd二次复核后只发9个子PID TERM，9父随之退出，最终0残留。root回读确认范围正确。按root要求只读核对12历史：9完成receipt的27份产物SHA一致，9受影响run均从未完成receipt且原已INVALID；无终止前摘要，不能确定其raw字节变化，未改旧receipt/raw/hash。20/21未重跑。
- root通知61 fresh merger正独占INT写租约，73尚未release；依指示保留9产品暂存树cfdcaf5e，不再合INT/commit/Rust，待其最终INT身份和hook窗口。

- root正式交付唯一Rust窗口后，保留9产品暂存并FF合f426bf4d；71输入字节相同，最终tree55a476e4。自身/73完整Rust union只2本地包25路径不同；旧实际worker544a8326…gzip/解压SHA保留，clean dry-run70文件360.2MiB，再只clean desktop/protocol，未动外部依赖或全target。
- 正常hook28遇PNPM error工作区安装入口拒绝，原件保留；29先核对605实际链接均私有，正常offline/frozen/ignore-scripts/clone-or-copy更新安装状态。锁/manifest/产品字节不变；安装前未采全部包/shim/meta摘要，未倒填。后置19984包代码全同APFS来源当前字节，两个root alias新增，82shim/3meta摘要保存。
- 正常hook30实际Node367/48 PASS，fixtures118/125+7FAIL，缺Codex固定资产是根因，后续chmod是次生；Rust unit未开始。31按root授权从74 cf40cb3e仅copy8个runtime-lock资产/许可并逐SHA校验，产品verifyRuntimes通过，不执行Codex/下载/签名。
- 正常hook32完整PASS，产品commit b59a254d、tree55a476e4；Node367/48/125，Rust923 PASS/0FAIL/25ignored（desktop791/21ignored），协议/格式/类型/Clippy通过。33保存20个实际binary SHA/depInfo，新desktop21873fcf…只含自身manifest，必要2exe gzip/解压核对；source9SHA未变。
- 进程观察首次筛选漏相对argv0，第二次时hook已结束；不当作运行数或释放证明。旧text grep只匹配自身审计shell。33严格argv0+target lsof复查0执行者/无打开文件，已正式归还窗口给root/57，之后不再读写target或运行Rust。
- 仅收束本票交付档案，准备正常纯证据Git提交；其真实提交身份/clean回读由最终handback与Git日志提供，避免自引用hash。未关票/改root README或SYNC/推送/main/GitHub。
