# 61静态合流与73 WIP保留

本树正常FF从802cf389144b91433d8eec9b177773d4ca892be1至root给定INT **50ce3a7a82bf9bc20ee78633ac4b47346abaf9c8**，产品01b4ce0d。branch仍codex/p1-73-window-quit，73 WIP未提交、index/unmerged空、不自关73/不改47或76。本轮无Cargo/full/native/commit，未操作target、未安装或改动私有runtime。

先在 `/private/tmp/durio-p1-73-pre61-20261107-1` 完整保存27 tracked与7037 untracked共7064路径的字节/模式/链接、原index、full-index binary diff、status及原sparse配置。manifest **cd7e90491ffec295dc6bb48cb06edd6c1ad55a0d8b373f3afd04ffa697ee1798**。3560个与旧pre57不可变副本相同的文件逐字回读验证后引用原副本，3504新增/变化文件APFS保存，二次全表核验 live/index不变；不重复旧全量snapshot，ignored target/deps不复制。

FF前只在本树已有non-cone sparse规则上追加排除 `.scratch/durio-macos-v1/deliveries/61-pi-coding-tools/gate-record-failure-20261107/fix/`，incoming690项均为指定commit的Git blob，合计347325636B从未在本树物化。原D57排除保留，7371产品/WIP/原native/RED/raw保护路径前后字节/模式/链接相同，无产品/runtime依赖指向被排除归档；原件仍在Git/INT/source61。sparse61原配置、object清单与receipt在外部备份，副本receipt在checks/integration-61-static-1。

回读VERIFIED后只把27个自有tracked路径恢复旧HEAD，正常`merge --ff-only 50ce…`，再`git apply --3way --binary`恢复自身WIP。唯一冲突Supervisor有两hunk：第一保留61 cfg(test) TestProcesses和73 Lifecycle两个字段；第二保留73的受管launch::start/Child/Log/Channel/Launch Join与Admission，将61只读真实spawn身份观察移到现有LaunchOwner（共享同一TestProcesses Arc、实际child.id后记录），没有回退到旧未受管启动。61类型/默认初始化/只读test_processes方法保留。原三方stage/marker/首次apply输出都在外部conflicts；一次长context匹配失败没有写入，随后逐hunk按实际含义解决，不自动偏选。

相对保存WIP只有3个文件有有意增量：RunManager共享helper注释“审批”改“必要记录”；Supervisor增61的type/field/init/method；untracked supervisor/launch.rs接入上述只读观察。其余25 tracked与7036 untracked字节/模式/链接保持。61另外5个非重叠产品文件（真实buffer_gate→not_started_for_gap、测试helper可见性、旧controls用例迁移与files模块/永久两用例）与INT原字节完全相同。extra_cleanup/account-home/commonFx等73已有接缝原字节不变；未丢Lifecycle/owner memo/fullstop或57原始NotStarted原因。

轻量当前175输入binding **824c644cb95497a23ff9d3873d447ad01d5b15dd56a5c28c65e7277511ac977c** 在checks/integration-61-static-1/binding.json，无新source全量复制；receipt和3份共享delta/冲突决策可回读。私有20067代码/605链接稳定，未从INT ignored依赖复制。61永久两用例与真正受合流影响的73握手/正常停止控制待root之后Rust窗口；旧174/更早PASS保留原身份，未追认为当前175运行。

下一静态最小组在host-unresolved-next-preparation-1：历史Pending Terminal/Job（复用72 left_instance三owner，无历史进程）、Unrecorded Attempt（复用71 typed历史/真实Host重开，无Provider调用）两个RED提案及已持久Completed正对照；附5合流直接控制精确计划。FINAL-JOIN-SOURCES.md只列真实final原子流程/Join拥有缺口，未写新生产实现。73仍未完成，后续产品只在真实RED后修改。
