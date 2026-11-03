# 票 48 review-3 独立复审汇总

固定范围：b277a814ada68a4d2e5febeb3f44b8165c5bb223 → 176c206eaa069c4693a8cfa834433c14e400efad。
最终代码：5824968c5779a53f463d4c25239fa986547067fc；分支 codex/p1-48-upgrade-snapshot；仓库 /Users/nineofour/Durio-desktop。
两位独立reviewer从新上下文分别完成Standards与Spec；协调者核对冻结差异、测试、原始回执和闭合探针适用性。

## 结论

A/B功能闭合，未发现剩余产品缺陷或P0–P2功能阻塞。Standards 0项；Spec 1项P3范围偏离。该范围问题与技术正确性分开，不视为已获得用户接收。

## A/B闭合

- A：inspect返回实际IntegrityCheck与Option<Existing>，空库判定不再抹去Passed；只读空库保留Passed并以WriteOpenFailed阻止启动，可写空库正确建库且不做快照。
- B：VersionUnreadable保留已完成核对和版本读取/解释失败原因，不强转负版本、不默认零、不把非法库当新库；先核对后版本的顺序保持。
- 宿主回归检查Host::start的阻止结果、host.log相同报告、无执行侧资源、原库不变及P0 /ws与reply保留。正常退出非数据库的分类变为VersionUnreadable{NotRun}，真实打不开仍Unreadable，异常退出的数据页损坏仍Damaged；符合实际失败阶段。
- 第104行原判断原样保留，追加日期勘误和两个确定性反例，没有重写先前验证史。

## SPEC48-R3-SCOPE-01 / P3：059becf6为第三个邻接显示分支

位置：apps/desktop/src/startupView.ts:85-89；提交059becf6。
原范围限定“只修A/B两条进度丢失分支并更正说明”。该提交修复无核心库文件+异常退出+NotRun时的文案；这个场景的Rust报告原本正确，而A/B修复后都是Passed，不依赖此NotRun改动。
此项技术正确、低风险，未扩大产品能力，建议保留；但它是已披露的额外行为，应由用户单独接收或从交付候选移出。评审不自行撤销、改写或补授权。

## 已核对证据

- 最终pnpm check为267项PASS：Rust170（宿主154）、前端37、Gateway24、脚本36；76份inputs/inputsAfter与当前文件匹配，原plan/stdout/stderr摘要一致。
- review-2目录内13份receipt的原始产物摘要全部匹配；失败、无效运行及后续结果保留。
- closure-probe/run2绑定cc27fb32；5份被测生产源码哈希仍与当前候选相同，后续5824968c只新增19行测试。5场景报告/投影可复用；3个被阻止场景原库前后哈希一致。见closure-audit.json。
- 手工变异覆盖Passed丢失、版本失败降回Unreadable及版本0非空库保护等关键分支。本轮新存活边界已补测；旧事务开始错误版本号的存活不是本轮新增行为，保持披露，不扩为额外修复。
- review-1材料、旧截图与desktop日志在本轮范围无变化；父票47 SHA-256为30f281b1bbdc715968c1c439879cf7b6e97aa7ef0daae547941f8da3a758f564。

## 边界与状态

未重复完整测试或另跑新探针；既有确定性证据经适用性核对复用。未重新实机，UI结论只来自测试与真实报告投影；不宣称原生桌面新候选验收。瞬时I/O、sqlite_schema单独失败、改名/目录同步注入、OS崩溃/断电等未覆盖仍保留，不把缺少独立场景数量当缺陷。
工作区干净、HEAD仍为176c206e。本轮未修改源码/票据、未提交/推送/合并/写GitHub，未关闭票48，未触碰票49。票48等待用户验收及额外范围取舍。

材料：candidate.json、source.diff、standards-REPORT.md、spec-REPORT.md、evidence-audit.json、closure-audit.json。
Standards：0项，无最严重项；Spec：1项，最高P3（范围偏离），功能遗漏/错误实现0项。
