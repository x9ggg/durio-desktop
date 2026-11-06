# #61 完整扩展的新产品静态绑定

当前候选 [bound-extension-7511556b-1](../bound-extension-7511556b-1/) 绑定产品 `7511556b0ad9dca8beea66c043e0fa7a6c8e6989`，**仅静态通过，未编译、未运行**。原8点／独立F2的最小包仍是 `bound-7511556b-1`；本扩展没有进入它的唯一窗口。

复用 [第一版设计与来源说明](../extension-candidates-20261107-1/README.md)，保留原件；本版 foundation 适配已提交 `test_account_home`／`owned_pid` 与 Fx `extra_cleanup` 字段。实际源码前后、完整 fixture.diff、source-map、全源和runtime manifest、单点补丁、精确计划／比较命令均在新 bound 中。私有 Node/Pi 使用已验证历史安装闭包的独立 APFS clone，旧安装 lock 与当前源码 lock 分开记录，没有安装或下载依赖。

[静态报告](../static-verify-extension-7511556b-1.json)：338 源、21,999 runtime文件、597链接、20补丁正反核对、53份同参数计划和13个精确FQN。包含18行为点，以及RM56／57两点只等待真实compiler E0004后归INVALID_COMPILE的控制；后两没有K compare。当前 source/runtime 身份已记录，实际binary身份和compiler证据均无。新worker尚未seal，runtime_authorized=false；原预运行入口实际拒绝125。

额外12点按7场景候选准备：wire-repeat-first(RM55)、wire-overlap(r27)、wire-nonread-edit(r31)、F3-pause-result(r40/r41)、F4-two-edit-runs(r36–39)、F5-halted-edit-result(r42)、wire-total-decision(RM56/57)。前三个是明确的协议健壮性输入，不是Pi自然串行行为。所有有限门控、资源与判断限制沿用第一版；F1四点不重跑。

该包在最小F2运行期间保持未提交，执行时HEAD维持229a5300。需要root安排下一静态归档／seal及新独占执行窗口；如果产品pin变化，须另建新绑定。未准备的运行证据为全部18行为点的fresh baseline／mutation／restored／资源与artifact audit，和两点实际编译INVALID；静态准备不替代这些证据。动作见LOG。

后续F2第二窗口已捕捉有效Running业务RED且RESOURCE_VALID，详见runtime-window-F2-20261107-2。完整扩展没有进入该次运行；修复后必须新pin重绑，不弱化终态要求。
