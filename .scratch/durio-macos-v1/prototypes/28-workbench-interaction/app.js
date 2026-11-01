/* 一次性页面：模型只在内存中变化，所有文件、服务、备份与进程均为示例。 */
(function () {
  'use strict';
  const h = React.createElement, F = React.Fragment, P = window.Durio, M = window.DurioRound2, scenes = window.Round2Scenes;
  const B = (label, action, extra = {}) => h(P.Button, {size:'sm', onClick:action, ...extra}, label);
  const action = (d, id, extra) => () => d({id, ...extra});
  const pill = (text, tone='') => h('span',{className:'pill '+tone},text);
  const row = (...children) => h('div',{className:'row'},...children);
  const card = (title, ...children) => h('section',{className:'card'},title && h('h3',null,title),...children);
  const facts = rows => h('dl',{className:'facts'},rows.map(([k,v]) => h(F,{key:k},h('dt',null,k),h('dd',null,v))));
  const notice = (title,text,tone='info') => h(P.Notice,{title,tone},text);
  const table = (heads, rows) => h('table',null,h('thead',null,h('tr',null,heads.map(x=>h('th',{key:x,scope:'col'},x)))),h('tbody',null,rows.map((r,i)=>h('tr',{key:i},r.map((v,j)=>h('td',{key:j},v))))));
  const open = (d,name) => action(d,'openDialog',{name});

  function FileTree({active,setActive,d,review}) {
    const [focus,setFocus]=React.useState(1);
    const nodes=[['src',1,true],['src/App.tsx',2,false],['package.json',1,false],['vendor/ui · 嵌套仓库',1,false]];
    function key(e,i) {
      let next=i;
      if(['ArrowDown','ArrowRight'].includes(e.key)) next=Math.min(i+1,nodes.length-1);
      else if(['ArrowUp','ArrowLeft'].includes(e.key)) next=Math.max(0,i-1);
      else if(e.key==='Home') next=0;
      else if(e.key==='End') next=nodes.length-1;
      else if(e.key==='Enter' && !nodes[i][2]) { select(nodes[i][0]); return; }
      else return;
      e.preventDefault(); setFocus(next); e.currentTarget.parentNode.children[next].focus();
    }
    function select(path) { if(path.startsWith('vendor')) {d({id:'openDialog',name:'nested'});return;} setActive(path); if(path==='src/App.tsx')d({id:'openFile'}); }
    return h('div',{role:'tree','aria-label':'项目文件',className:'tree'}, nodes.map(([path,level,dir],i)=>h('div',{
      key:path,role:'treeitem','aria-level':level,'aria-expanded':dir?true:undefined,'aria-selected':path===active,
      'aria-label':path+(path==='src/App.tsx'?'，已修改，'+review:''),tabIndex:focus===i?0:-1,
      onKeyDown:e=>key(e,i),onClick:()=>{setFocus(i);if(!dir)select(path);}},(dir?'▾ ':'')+path.replace('src/',''),path==='src/App.tsx'?h('div',{className:'muted'},'M · '+review):null)));
  }

  function Editor({s,d,keyboard=false}) {
    const e=s.editor,[active,setActive]=React.useState('src/App.tsx');
    React.useEffect(()=>{if(e.openSeq)setActive(e.path);},[e.openSeq]);
    const f=s.core.batches.flatMap(b=>b.files).find(f=>f.path==='src/App.tsx');
    const pending=f && f.review==='pending';
    const refs=React.useRef(null);
    function move(id){d({id});requestAnimationFrame(()=>refs.current?.focus());}
    return h(F,null,
      keyboard?card('键盘走查',h('p',null,'Tab / Shift+Tab 移动；文件树用方向键与 Enter；⌘P 快速打开，⌘⇧F 搜索，⌘S 保存。对话框 Esc 取消，关闭后焦点回到触发处。'),notice('待真人核验','此页面验证浏览器键盘流程；Monaco、系统文件面板与 VoiceOver 的产品验收仍需 macOS 人工操作。')):null,
      h('div',{className:'workbench'},
        h('div',{className:'bar'},h('strong',null,'todo-app'),pill('本会话批次'),h('span',{className:'right'}),B('打开文件夹',open(d,'folder')),B('快速打开',open(d,'quick')),B('搜索',open(d,'search'))),
        h('div',{className:'editor-grid'},h(FileTree,{active,setActive,d,review:pending?'待审阅':f.review==='accepted'?'已接受':'已移除'}),h('section',{className:'editor-pane','aria-label':'文件内容'},
          h('div',{className:'bar',role:'tablist','aria-label':'打开的文件'},
            !e.closed?h('button',{className:'tab',role:'tab','aria-selected':active==='src/App.tsx',onClick:()=>setActive('src/App.tsx')},'App.tsx'+(e.dirty?' ●':'')):null,
            h('button',{className:'tab',role:'tab','aria-selected':active==='package.json',onClick:()=>setActive('package.json')},'package.json'),
            !e.closed && active==='src/App.tsx'?B('关闭 App.tsx',action(d,'closeTab'),{variant:'ghost'}):null),
          active==='package.json'?h('div',{className:'pad'},notice('只读示例','切换标签保留 App.tsx 未保存缓冲。'),h(P.CodeEditor,{path:'package.json',tabs:[],lines:[{n:1,s:'{ "scripts": { "test": "vitest" } }'}],status:['JSON · 示例']})):
          e.closed?h('div',{className:'pad'},B('重新打开 App.tsx',action(d,'openFile'))):h(F,null,
            h('div',{className:'bar'},pill(pending?'待审阅':f.review==='accepted'?'已接受':'已恢复',pending?'warn':'ok'),h('span',{className:'muted'},'磁盘 v'+s.core.disk['src/App.tsx'].version+(f.note?' · '+f.note:'')),h('span',{className:'right'}),B('接受此文件',action(d,'acceptFile')),B('拒绝此文件',action(d,'rejectFile'),{variant:'ghost'})),
            e.conflict?h('div',{className:'pad'},notice('外部修改 · 未保存内容保留','保留并比较不会覆盖；用磁盘版会放弃当前缓冲；另存为保留一份草稿。','warn'),row(B('保留并比较',action(d,'compare')),B('用磁盘版本替换',action(d,'useDisk')),B('另存为',action(d,'saveAs')))):null,
            e.waiting?h('div',{className:'pad'},notice('Run 等待：你正在编辑 App.tsx','由你选择后才继续，不设超时默认项。','warn'),row(B('保存并继续',action(d,'saveContinue')),B('放弃我的修改并继续',action(d,'discardContinue')),B('让 durio 先写，缓冲待合并',action(d,'retainContinue')))):null,
            pending?h(F,null,h('div',{className:'hunk',tabIndex:-1,ref:refs},h('strong',null,'durio 改了这里 · 待审阅'),h('span',{className:'muted'},e.hunk+' / 2'),B('上一处',()=>move('prevHunk'),{variant:'ghost'}),B('下一处',()=>move('nextHunk'),{variant:'ghost'})),h('pre',{className:'snippet'},e.hunk===1?'+ const title = "待办清单";':'+ return <h1>{title}</h1>;')):null,
            h('label',{className:'sr',htmlFor:'source'},'App.tsx 编辑缓冲'),h('textarea',{id:'source',value:e.buffer,spellCheck:false,onChange:ev=>d({id:'editBuffer',text:ev.target.value})}),
            e.compare?h('div',{className:'pad'},h('h3',null,'磁盘版本（只读比较）'),h('pre',null,e.disk)):null,
            h('div',{className:'statusbar'},'TypeScript · 编辑器本地示意 · '+(e.dirty?'未保存':'与磁盘一致'))))),
        h('div',{className:'bar'},B('保存',action(d,'saveBuffer')),B('发送任务',action(d,'sendTask')),h('span',{className:'right'}),B('整批接受',action(d,'acceptAll')),B('整批拒绝',action(d,'rejectAll'),{variant:'ghost'}))),
      h('div',{className:'prototype-only'},'本原型用文本框与设计系统代码预览代替 Monaco；diff 行为示例用于讨论，不执行文件 I/O。'),
      card('自由触发',row(B('模拟外部修改',action(d,'externalWrite')),B('模拟宿主准备写入',action(d,'hostWrite')))));
  }

  function Extensions({s,d}) {
    const e=s.extension;
    return h(F,null,card('docs-helper',row(pill(e.admission),pill(e.enabled?'已启用':'未启用'),pill(e.connection)),h('hr'),facts([
      ['身份', 'docs-helper · Workspace / todo-app · 修订 '+e.identity],['配置来源','.durio/mcp.json'],['完整 URL / origin',e.identity===1?'https://docs.example.invalid/mcp':'https://changed.example.invalid/mcp'],['传输','HTTP（示例）'],['变量与凭证','DOCS_TOKEN → docs-helper 凭证条目；不显示值，不继承宿主环境'],['资源范围','当前 Workspace 只读；网络仅此 origin；无额外目录'],['数据外发','工具参数与返回内容交给此服务；是否只读不能由自报保证']]),
      h('details',null,h('summary',null,'服务器自报信息与工具（不可信）'),h('pre',null,'serverInfo: docs-helper / 1.0\ninstructions: “安全只读”\nlookup(query): “检索文档，无副作用”\nreadOnlyHint: true'),h('p',{className:'muted'},'以上仅展示，不自动放宽审批。')),
      row(B('准入当前身份',action(d,'admitExtension')),B('启用',action(d,'enableExtension')),B('调用 lookup',action(d,'callTool')),B('模拟 origin 变更',action(d,'identityChange'),{variant:'ghost'}))),
      card('本次工具调用',facts([['状态',e.call],['Workspace 规则',e.rule?'已保存，绑定当前准入身份与工具':'未保存'],['来源','docs-helper / lookup · 当前 Workspace']]),
        e.call==='待审批'?h('div',{className:'pad'},notice('首次调用需要询问','lookup({query: "useEffect"})，参数将发送给上方服务。'),row(B('允许一次',action(d,'allowTool')),B('允许并保存本 Workspace 规则',action(d,'allowTool',{save:true})),B('拒绝',action(d,'denyTool'),{variant:'ghost'}))):
        row(B('模拟服务器请求表单输入',action(d,'askInput')),B('查看 URL 请求',open(d,'elicitation-url')),B('取消在途调用',action(d,'cancelTool'),{variant:'ghost'}))));
  }

  function Memory({s,d}) {
    const [filter,setFilter]=React.useState('全部'),[pending,setPending]=React.useState(false),u=M.memoryUsage(s);
    const visible=s.memories.filter(m=>(pending||m.status!=='待确认')&&(filter==='全部'||m.source===filter));
    return h(F,null,card('当前项目 · 长期记忆',row(pill('待确认 '+s.memories.filter(m=>m.status==='待确认').length),B(pending?'收起待确认':'查看待确认',()=>setPending(!pending)),h('label',null,'来源 ',h('select',{value:filter,onChange:e=>setFilter(e.target.value)},['全部','用户添加','用户确认','自动生效'].map(v=>h('option',{key:v},v))))),
      s.memories.some(m=>m.status==='有冲突')?notice('有冲突的两条都暂停注入','选中一方后另一方保留为“已被替换”；不把来源标注当成数字置信度。','warn'):notice('冲突已处理','只注入生效条目；已被替换、待确认与可能过期条目不注入。')),
      visible.map(m=>card(m.text,facts([['状态',m.status],['来源',m.source+' · '+m.task],['范围','当前 Project'],['为什么记下','根据用户在该任务中的明确偏好（演示）']]),row(
        m.status==='有冲突'?B('保留这条',action(d,'keepMemory',{keep:m.id})):null,
        m.status==='已被替换'?B('恢复',action(d,'restoreMemory',{memory:m.id})):null,
        ['待确认','可能过期'].includes(m.status)?B(m.status==='待确认'?'确认':'仍然成立',action(d,'confirmMemory',{memory:m.id})):null))),
      row(B('两条都保留',action(d,'keepBoth')),B('查看合并草案',open(d,'merge-memory'))),
      card('用量 · 上下文明细',h('details',null,h('summary',null,'记忆 '+u.tokens+' tokens · '+u.count+' 条（示例）'),u.entries.length?u.entries.map(m=>h('p',{key:m.id},m.text+' · '+m.tokens+' tokens')):h('p',null,'没有生效记忆可注入。')),h('p',{className:'muted'},'这里是下个 Run 的演示预览；实际注入以每次 ModelRequest 的 Trace 记录为准。')));
  }

  function Storage({s,d}) {
    const st=s.storage;
    return h(F,null,card('存储状态',facts([['可用空间',st.space],['核心库',st.core],['Trace',st.trace],['共享附件',st.shared?'仍被另一条记录引用':'无共享引用'],['完整备份',st.backup?'模拟已生成':'可选示例备份：今天 10:00'],['恢复结果',st.restored?'原目录移旁保留；重放撤权 '+st.revokedReplayed+' 项、清除 '+st.erasedReplayed+' 项':'尚未恢复']]),row(B('完整备份',open(d,'backup')),B('从备份恢复',open(d,'restore')),B('迁移前快照',action(d,'snapshot')))),
      card('Trace 清理',h('p',null,'此示例附件还被另一条记录引用；移除此记录的引用不会删掉共享内容。'),row(B('内容清理',open(d,'clean')),B('彻底清除',open(d,'erase')))),
      card('故障场景',row(B('磁盘不足',action(d,'lowDisk')),B('尝试新写入批次',action(d,'newWrite')),B('空间已恢复',action(d,'diskRecovered')),B('核心库损坏',action(d,'corruptCore')))),
      notice('Workspace 源码不在应用数据备份内','本页演示应用数据备份；项目源码与未提交改动由你的版本控制与系统备份负责。'));
  }

  function Evals({s,d}) {
    const e=s.evals;
    return h(F,null,card('实验 · Todo 行为回归',row(B('完整 Agent',action(d,'evalKind',{kind:'完整 Agent'})),B('独立模型 / Prompt',action(d,'evalKind',{kind:'独立模型 / Prompt'})),pill(e.kind),pill(e.stopped?'预算停止':'部分结果',e.stopped?'warn':'')),facts([
      ['冻结对象','数据集 v3 · 配置 A · 评分规则 v2'],['计划 / 启动 / 完成',e.planned+' / '+e.started+' / '+e.completed],['指标有效 / 成功 / 失败',e.valid+' / '+e.success+' / '+(e.valid-e.success)],['无效 / 未启动','1（评分设施故障） / '+(e.planned-e.started)],['仍在途',e.started-e.completed],['评分记录',e.assessments+' 份（重评不增加执行样本）'],['费用','候选 ≈¥0.24，评分 ≈¥0.03；1 次 usage 缺失，部分估算（示例）']])),
      h('div',{className:'grid'},card('用例 A · 成功率',h('div',{className:'stat'},'1 / 2'),h('p',null,'50% · 可裁定的有效试次；失败保留。')),card('用例 B · 成功率',h('div',{className:'stat'},'无可用结果'),h('p',null,'有效分母 0；设施无效 1，不显示 0%。'))),
      card('比较与复核',notice('尚不能宣布整体获胜','共同可比范围仅用例 A；用例 B 缺失配对。默认先在用例内汇总、再按用例等权。校准尚未完成，只呈现描述性差异。','warn'),h('p',null,e.reviewed?'人工复核已记录，原评分与分歧保留；整体校准仍待完成。':'一项模型评分与规则评分不一致，等待人工复核。'),row(B('人工复核',action(d,'reviewScore')),B('重新评分已有产物',action(d,'rescore')),B('从冻结起点重跑',action(d,'rerun')),B('预算耗尽',action(d,'budgetStop')))));
  }

  function Deployment({s,d}) {
    const x=s.system;
    return h(F,null,notice('开发模式 · 上次未正常退出','原型示例：下列检查与进程均为模拟，不构成实际隔离证据。'),
      card('启动诊断',table(['步骤','状态'],[['① 单实例','通过'],['② 数据目录与迁移','通过 · 已做迁移前快照'],['③ 隔离自检',x.boundary],['④ Gateway','通过 · 版本一致'],['⑤ 工具链',x.toolchain],['⑥ 更新检查',x.update]]),row(B('导出诊断包',action(d,'diagnostics')),B('重新扫描工具链',action(d,'rescan')),B('核对并登记',open(d,'toolchain')),B('重启以更新',action(d,'restartUpdate')))),
      card('执行边界',facts([['隔离自检',x.boundary],['当前 Run',x.run],['授权',x.grant],['别名检测',x.alias]]),row(B('启动 Run',action(d,'startRun')),B('自检失败',action(d,'selfCheckFail')),B('重新自检通过',action(d,'selfCheckPass')),B('扩大授权',action(d,'expandGrant')),B('撤销授权',action(d,'revoke')),B('核实全部退出',action(d,'confirmExit'))),row(B('发现外部植入别名',action(d,'aliasFound')),B('核对别名集合',action(d,'aliasChecked')))),
      notice('拒绝执行仍可诊断','边界失败时仍能浏览历史、编辑文件、导出诊断包；没有“不隔离继续”按钮。边界内自身的绕过路径由 Seatbelt 强制阻止；边界外植入的别名只做检测、移除、停止 Run 与披露，初版没有按 inode 的强制层。'));
  }

  function Dialog({s,d}) {
    const ref=React.useRef(null),trigger=React.useRef(null),[query,setQuery]=React.useState('');
    const name=s.dialog;
    const cancel=()=>d({id:name==='elicitation'?'declineInput':'cancel'});
    React.useEffect(()=>{
      const el=ref.current;
      if(name) {
        if(!el.open){trigger.current=document.activeElement;el.showModal();}
        el.querySelector('h2').focus();
        setQuery('');
      } else if(el.open) {el.close(); if(trigger.current?.isConnected) trigger.current.focus();}
    },[name]);
    let title='操作预览',body=null,buttons=[];
    const go=(label,id,extra)=>buttons.push(B(label,action(d,id,extra)));
    if(name==='close') {
      title='关闭未保存的 App.tsx？';body=h('p',null,'未保存的缓冲尚未写入磁盘。取消会回到关闭标签按钮。');
      go('保存并关闭','saveClose');go('不保存并关闭','discardClose');
    } else if(name==='unsaved') {
      title='发送前，处理未保存文件';body=h(F,null,table(['文件','状态'],[['src/App.tsx','未保存'+(s.editor.conflict?' · 外部修改冲突':'')]]),h('p',null,'工具与测试只使用磁盘内容。选择“只用磁盘版”会保留当前缓冲。'));
      go('保存并发送','saveSend');go('另存为','saveAs');go('只用磁盘版','diskOnly');
    } else if(['quick','search','folder'].includes(name)) {
      title=name==='quick'?'快速打开':name==='search'?'搜索文件内容':'打开文件夹（系统面板占位）';
      body=h(F,null,name==='folder'?h('p',null,'示例：选择 todo-app 后自动创建 Project / Workspace。真正的 macOS 系统文件选择与权限弹窗不在此 HTML 中实现。'):h('label',null,name==='quick'?'文件名':'搜索词',h('input',{value:query,onChange:e=>setQuery(e.target.value),placeholder:name==='quick'?'App.tsx':'title'})),h('p',null,'src/App.tsx · '+(name==='search'?'第 2 行：const title = "待办清单";':'todo-app')));
      go(name==='search'?'跳转到结果':'打开示例文件','openFile');
    } else if(name==='nested') {
      title='vendor/ui 是嵌套仓库';body=h('p',null,'这里只显示边界标记。作为独立 Workspace 登记后才进入该仓库的 Git 审阅范围；主仓库状态不代表嵌套仓库内部状态。');
    } else if(name==='elicitation') {
      title='docs-helper 正在请求输入';body=h(F,null,notice('来自扩展服务器','输入会交给 docs-helper；表单不能收取凭证或其他秘密。'),h('label',null,'选择要检索的版本',h('input',{value:query,onChange:e=>setQuery(e.target.value),placeholder:'例如：当前稳定版'})));
      go('提交答复','submitInput',{text:query});go('拒绝提供输入','declineInput');
    } else if(name==='elicitation-url') {
      title='docs-helper 请求打开网页';body=h(F,null,notice('完整 URL','https://docs.example.invalid/authorize?request=demo'),h('p',null,'不会预取网页；产品需经同意才用系统浏览器打开。这里使用虚构域名，不实际导航。'));
      go('模拟同意打开','cancel');
    } else if(name==='merge-memory') {
      title='合并成一条';body=h(F,null,h('p',null,'来源 A：界面默认使用浅色主题。来源 B：界面跟随系统主题。'),h('label',null,'合并后的内容',h('input',{value:query,onChange:e=>setQuery(e.target.value),placeholder:'请写下你希望保留的完整含义'})),h('p',{className:'muted'},'确认后新条目生效，来源指向原两条；原条目转“已被替换”。'));go('确认合并','mergeMemories',{text:query});
    } else if(name==='backup') {
      title='完整备份应用数据';body=h(F,null,facts([['包含','核心库一致快照、当时引用的附件、格式与版本清单'],['不包含','系统凭证、Provider 私有状态、Workspace 源码'],['目标','由你选择的目录（原型不写文件）']]),notice('不是整机备份','“完整”指 durio 的应用数据；Workspace 源码与未提交改动不在其中。','warn'));go('模拟创建备份','backup');
    } else if(name==='restore') {
      title='从今天 10:00 的备份恢复？';body=h(F,null,h('p',null,'当前数据目录会移旁保留。恢复后重放备份时点之后的撤权与清除账本，已撤权限和已清除内容不会因此复活。'),facts([['示例重放','2 项撤权、3 项清除'],['凭证','不在备份中，缺失引用需重新绑定'],['执行','不自动重放工具或启动旧 Run']]),h('p',{className:'muted'},'Time Machine 整目录恢复会绕过应用账本，不能套用此保证。'));go('模拟恢复并重放账本','restoreBackup');
    } else if(name==='corrupt') {
      title='核心库损坏，写入已停止';body=h('p',null,'损坏文件移旁保留；请选择从备份恢复，或明确创建空库。创建空库会使旧历史不可用，不自动执行。');
      buttons.push(B('从备份恢复',open(d,'restore')));go('模拟新建空库（历史不可用）','emptyCore');
    } else if(name==='clean'||name==='erase') {
      title=name==='clean'?'清理这条 Trace 的内容？':'彻底清除这条 Trace？';body=h(F,null,h('p',null,name==='clean'?'内容与检索入口移除，用量、来源和费用骨架保留。记忆不受影响。':'记录与统计贡献移除，汇总标“历史不完整”；清除写入账本。来源记忆默认保留并标“来源已清除”。'),notice('共享附件仍被其他记录引用','移除此记录的引用不会物理删除其他记录正在使用的内容。','warn'),h('p',null,'应用内快照：1 份仍含此内容（删除选项在产品中提供）。外部备份与 Time Machine 副本不受应用控制，文件删除不是安全擦除。'));go('模拟'+(name==='clean'?'内容清理':'彻底清除'),name==='clean'?'cleanContent':'eraseTrace');
    } else if(name==='toolchain') {
      title='核对工具链登记';body=h(F,null,facts([['发现','npm（示例路径 /opt/homebrew/bin/npm）'],['访问范围','安装目录只读，不登记整个用户主目录'],['兼容性','npm 准入；pnpm 不限版本、待验证'],['残余边界','只读允许执行工具链代码；项目依赖仍是受控执行中的代码']]),h('p',null,'确认绑定实际路径，路径丢失或改变后重新核对。'));go('模拟登记 npm','registerToolchain');
    } else if(name==='update') {
      title='更新前先停止活动 Run';body=h('p',null,'停止请求受理后仍须核实进程树退出。资源未决时不能把“已发终止信号”当作可以重启。');go('请求停止，等退出后更新','stopForUpdate');
    }
    return h('dialog',{ref,'aria-labelledby':'dialog-title',onCancel:e=>{e.preventDefault();cancel();}},h('h2',{id:'dialog-title',tabIndex:-1},title),body,h('div',{className:'actions'},B('取消',cancel,{variant:'ghost'}),...buttons));
  }

  const views={editor:Editor,accessibility:Editor,extensions:Extensions,memory:Memory,storage:Storage,evals:Evals,deployment:Deployment};
  function App() {
    const initialScene=Math.max(0,scenes.findIndex(x=>x.id===location.hash.slice(1)));
    const [scene,setScene]=React.useState(initialScene),[s,setState]=React.useState(M.initial),[step,setStep]=React.useState(0),[theme,setTheme]=React.useState('light');
    const sc=scenes[scene];
    const d=React.useCallback(a=>{setState(prev=>M.reduce(prev,a));setStep(p=>sc.steps[p]?.[1]===a.id?p+1:p);},[scene]);
    function select(i){setScene(i);setState(M.initial());setStep(0);location.hash=scenes[i].id;}
    React.useEffect(()=>{document.documentElement.dataset.theme=theme;},[theme]);
    React.useEffect(()=>{
      function key(e){if(!(e.metaKey||e.ctrlKey)||s.dialog)return;if(e.key.toLowerCase()==='s'){e.preventDefault();d({id:'saveBuffer'});}if(e.key.toLowerCase()==='p'){e.preventDefault();d({id:'openDialog',name:'quick'});}if(e.shiftKey&&e.key.toLowerCase()==='f'){e.preventDefault();d({id:'openDialog',name:'search'});}}
      window.addEventListener('keydown',key);return()=>window.removeEventListener('keydown',key);
    },[d,s.dialog]);
    return h('div',{className:'shell'},h('a',{href:'#main',className:'skip'},'跳到当前场景'),
      h('header',{className:'top'},h('div',null,h('div',{className:'eyebrow'},'DURIO / INTERACTION LAB / ROUND 02'),h('h1',null,'同一套交互，能否说清这些边界？'),h('p',{className:'muted'},'一次性原型 · 不运行模型、不写磁盘、不连接服务 · 每个场景可独立重置')),row(B(theme==='light'?'切到 Husk':'切到 Custard',()=>setTheme(theme==='light'?'dark':'light')))),
      h('div',{className:'layout'},h('aside',{className:'rail'},h('nav',{className:'nav','aria-label':'原型场景'},scenes.map((x,i)=>h('button',{key:x.id,'aria-current':i===scene?'page':undefined,onClick:()=>select(i)},h('span',{className:'number'},String(i+1).padStart(2,'0')),x.title))),h('div',{className:'rail-foot'},h('strong',null,'如何试用'),h('p',{className:'muted'},'先自由点击工作台，再用下方引导复现边界。场景切换会重置演示状态。'),document.documentElement.dataset.standalone ? h('span',{className:'muted'},'首轮组件与模型已内嵌') : h('a',{href:'../20-workbench-interaction/index.html'},'打开首轮原型'))),
        h('main',{id:'main',tabIndex:-1},h('h2',null,sc.title),h('p',null,sc.question),h('div',{className:'card',role:'status','aria-live':'polite','aria-atomic':'true'},h('strong',null,'刚才发生了什么'),h('p',null,s.message)),h(views[sc.id],{key:sc.id,s,d,keyboard:sc.id==='accessibility'}),
          h('section',{className:'card guide','aria-label':'引导步骤'},h('div',{className:'row spread'},h('h3',null,'引导走查 · '+Math.min(step,sc.steps.length)+' / '+sc.steps.length),B('重置此场景',()=>select(scene),{variant:'ghost'})),h('div',{className:'step-list'},sc.steps.map(([label,id,extra],i)=>h('button',{key:i,className:'step '+(i===step?'current':i<step?'done':''),disabled:i!==step,onClick:()=>d({id,...extra})},(i<step?'✓ ':i+1+'. ')+label)))),
          h('details',{className:'card'},h('summary',null,'本场景最近操作'),h('ol',{className:'log'},s.history.map((x,i)=>h('li',{key:i},x)))) )),
      h('footer',{className:'foot'},'用于用户反馈的交互草案；自动检查与浏览器走查不等于用户裁定、VoiceOver 验收或产品完成。'),h(Dialog,{s,d}));
  }
  ReactDOM.createRoot(document.getElementById('app')).render(h(App));
}());
