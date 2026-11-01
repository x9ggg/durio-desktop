window.Round2Scenes = [
  {id:'editor', title:'编辑器与审阅', question:'磁盘已改、缓冲未保存和待审阅版本，能否一眼分清？', steps:[
    ['输入一份未保存草稿','editBuffer',{text:'export const title = "我的未保存草稿";'}], ['模拟外部修改','externalWrite'], ['保留并比较','compare'], ['采用磁盘版本','useDisk'], ['接受旧版本（应刷新）','acceptFile'], ['再次接受当前文件','acceptFile'] ]},
  {id:'accessibility',title:'键盘与焦点',question:'不用鼠标，能否完成打开、编辑、审阅和未保存门控？',steps:[
    ['模拟打开文件夹','openDialog',{name:'folder'}],['打开示例文件','openFile'],['输入未保存内容','editBuffer',{text:'export const title = "键盘演示";'}],['关闭未保存标签','closeTab'],['取消关闭','cancel'],['发送任务触发门控','sendTask'] ]},
  {id:'extensions',title:'扩展准入',question:'准入、启用、首次调用授权和效果未知，能否分清？',steps:[
    ['先尝试调用（应拒绝）','callTool'],['准入当前身份','admitExtension'],['启用服务','enableExtension'],['首次调用','callTool'],['允许并保存 Workspace 规则','allowTool',{save:true}],['服务器请求输入','askInput'],['拒绝提供输入','declineInput'],['取消调用','cancelTool'],['模拟 origin 变更','identityChange'] ]},
  {id:'memory',title:'项目记忆',question:'哪条会注入，冲突如何处理，来源是否足够清楚？',steps:[
    ['保留“跟随系统”','keepMemory',{keep:'b'}],['确认一条待确认记忆','confirmMemory',{memory:'pending'}],['恢复被替换的旧记忆','restoreMemory',{memory:'a'}],['再次保留“跟随系统”','keepMemory',{keep:'b'}],['确认过期项仍然成立','confirmMemory',{memory:'old'}] ]},
  {id:'storage',title:'备份与清除',question:'完整备份的范围、恢复后果和两种清除是否足够明确？',steps:[
    ['查看完整备份清单','openDialog',{name:'backup'}],['模拟备份完成','backup'],['模拟磁盘不足','lowDisk'],['尝试新写入（应阻止）','newWrite'],['核对空间已恢复','diskRecovered'],['模拟核心库损坏','corruptCore'],['查看备份恢复后果','openDialog',{name:'restore'}],['模拟恢复与账本重放','restoreBackup'] ]},
  {id:'evals',title:'评测与分母',question:'重跑与重评、有效失败与设施无效、预算停止是否容易区分？',steps:[
    ['给已有产物重新评分','rescore'],['从冻结起点重跑一条计划试次','rerun'],['人工复核原评分','reviewScore'],['模拟整批预算耗尽','budgetStop'],['再次重跑（应拒绝）','rerun'] ]},
  {id:'deployment',title:'启动与执行边界',question:'拒绝执行、别名处置、待重启生效与停止未决，是否清楚？',steps:[
    ['模拟自检失败','selfCheckFail'],['尝试启动（应拒绝）','startRun'],['重新自检通过','selfCheckPass'],['模拟启动 Run','startRun'],['发现外部植入别名','aliasFound'],['核实进程树已退出','confirmExit'],['核对别名集合','aliasChecked'],['再次启动 Run','startRun'],['扩大授权','expandGrant'],['撤销授权','revoke'],['核实进程树已退出','confirmExit'] ]}
];
