# 续跑12过程记录

- 以未变异1122a57c产品为输入，编写独立只读API探针，不运行含KILL的原session.rs。监督器smoke验证正常完成及自建Python超时逐PID TERM；无BLOCKED。
- UTC02:13 baseline-0：组／不存在组通过，自身session EPERM。未开始枚举mutant。
- UTC02:17 baseline-1：测试二进制由Popen start_new_session隔离后，自身session仍EPERM。原先“继承调用环境可能影响”不是充分解释。
- UTC02:21 diagnosis-0：-7哨兵的大缓冲内存在真实PID0；getsid(0)等于调用者SID，running_process(0)=EPERM。立即向协调者报具体接口缺陷，没有扩展至发送信号。
- 协调者要求父→独立有限寿命子session对照，随后明确RCA足以指出接口问题，对照仅用于界定正常产品路径；要求冻结RED、完整PROC_ALL、own／child对照与精确source，不写产品实现。
- UTC02:32 diagnosis-1：仅自身session测试，完整打印1118项C返回前缀；caller62995、真实PID0与EPERM再次对应。phase red，实际process exit101、verdict TEST_FAILED，没有解释成变异K。
- UTC02:32 child-baseline-0：caller73062保持父session，已知child73434在自己的session；前后身份相同，返回[73434]，sleep3后Child.wait正常exit0。无清理信号。
- 回读五次receipt的输入前后hash、artifact SHA与各次runner／fixture快照；回读六组17步原始stdout／stderr、源码／rlib哈希、监督事件；旧11批2344文件未变。只读静态生成剩余111行表，全部可定位到1122候选的静态位点；这不证明函数或依赖没有漂移。
- 按协调者最新分工，本批冻结后交回checkpoint并让出slot。fresh64接修复及49个旧归属剩余项，包含受RED阻塞的9个枚举点。55／56／57／60／61共62行（含60的5个旧INVALID）等待票72候选。原始、target、工作树和遗留durio-probe.sh全部保留。
