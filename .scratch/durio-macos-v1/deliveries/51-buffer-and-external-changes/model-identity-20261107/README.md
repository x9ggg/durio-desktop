# 51 模型身份复用回归

同路径clean关闭与重开在下一次Monaco同步之前完成时，新Tab generation重置为1。现modelPlan只比较key/generation，会返回空create/dispose，继续使用旧内容模型且不为新Tab报告loaded。跨Workspace同路径也缺模型owner边界。真实调用点MonacoView的useEffect依赖state，不承诺观察每一个中间状态；控制器必须能应对合并后的状态。

原始两项Node RED及完整copy/hash见original-red、original-repro、source-binding.json；协调者已核对两项精确失败、无timeout/signal、raw hash/inputs稳定，并读到当前admit(newTab)=generation1、modelPlan(key/generation)与MonacoBinding.follow/useEffect调用点。它证明控制器/模型规划接缝缺口，不宣称真实React/Monaco原生时序已执行。原控制器为73 WIP，modelPlan逐字节等于a8；fresh修复者必须先在本次集成源重现真实RED再改产品，保留原件。

本票重新打开，由fresh fix51_model_identity处理；原Workspace归属修复、接受/关闭与全部证据保留，不抹掉已完成边界。修复应让每次打开/重载/恢复的buffer模型身份不可被旧实例冒用，同时保留现有owner、异步快照和revision语义，迟到loaded/edited等回调不能给同路径新Tab伪造状态。具体最小方案由实际源码与RED决定，不绑定必须新增某个字段。73保留自身quit队列改动，由其与最终修复交叉整合。

尚无本轮GREEN/全量/原生结论，不关闭47/76，不推送/main/GitHub。禁止触碰真实默认app data/cache、真实Keychain/签名/TCC/模型。
