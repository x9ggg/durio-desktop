# 最终结果所有权：caller取消后的真实Gateway结果

复用已知Host.shutdown接缝：当前Gateway从Host取出后，在可被取消的调用future中await Gateway.shutdown(self)；调用取消可能丢掉其真实监督任务结果，重复调用见None而默认干净。这里仅准备实际来源，不声明已证明该缺陷。172当前源逐字节snapshot、cfg(test) after-take hook完整拟源/diff、实际新测试和exact计划均保存；未应用/编译/执行，生产尚未修。

使用同一真实Host/自建account-home/Keychains/self_check/固定Gateway，实际gateway.log目录制造EISDIR。已捕获Gateway pid+started后在真实take之后扣住调用者，abort只作用于这次测试调用JoinHandle，再放闸。Gateway的实际监督任务/OwnedChild正常收束；只读确认捕获身份不再运行，不额外发任何PID/组信号。重复Host.shutdown完成当前其他监督器后，业务断言要求同Gateway实际结果/log失败仍在、重复结果一致、异常marker非空。进程已消失不能替代日志与结果完成；丢失结果本身是待验证业务缺口，不能把缺outcomes偷换成“资源验证成功”。

若取得有效RED，最小方向是在Host现有shutdown结果状态中持有受管任务Join（等待者取消不转移/丢弃句柄），任务持有实际Gateway/runs/terminals/area并汇总真实结果；重复等待读取同一memo。不能在first-stop调用这次最终shutdown；以后finish/cancel仍需同一Lifecycle原子裁定，late-failure保Pending和真实控制面已停止事实，force保持异常marker。完整Run.drive/relay exchange与pump/Terminal跟随与记录Join另按实际来源补，不从本项外推。

账户平台/真实默认数据/Keychain/模型/签名/TCC禁令保持；无Fx/backstop/helper override，只有本轮已批准的合成环境。本原件独立于Job/历史提案，二者目前都基于同172冻结候选，不可把各自whole-file proposal相互覆盖；实际应用须按模块增量三方合入再冻结。
