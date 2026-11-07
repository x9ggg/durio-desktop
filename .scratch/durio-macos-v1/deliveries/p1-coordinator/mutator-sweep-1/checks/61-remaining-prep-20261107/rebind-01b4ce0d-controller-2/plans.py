import json
from pathlib import Path
PYTHON = None
CASES = None

def dump(path,value):
    path.parent.mkdir(parents=True,exist_ok=True)
    with path.open("x") as stream: stream.write(json.dumps(value,ensure_ascii=False,indent=2)+"\n")

def generate_plans(out, worker, meta, pin, sources, rows, runtime):
    inputs = sorted({*['apps/desktop/src-tauri/src','apps/desktop/src','crates','packages/gateway/src','packages/protocol/src',
        'scripts/fake-upstream','scripts/agent-checks'], *[name for name in sources if name in
        ['Cargo.toml','Cargo.lock','package.json','pnpm-lock.yaml','pnpm-workspace.yaml','tsconfig.base.json',
         'packages/gateway/package.json','packages/gateway/tsconfig.json','packages/protocol/package.json'] or
        name.startswith('apps/desktop/src-tauri/') and not name.startswith('apps/desktop/src-tauri/src/')],
        *[meta.name+'/'+n for n in ['command.py','audit.py','execute_one.py','runtime_manifest.py','authorization.py','binding.json',
           'source-manifest.json','runtime-manifest.json','tool-manifest.json','environment.json',
           'short-tmp-identity.json','cases.json','source-map.json']]})
    commands, comparisons = [], []
    for case, info in CASES.items():
        case_root=out/'execution-root-1'/case; case_root.mkdir(parents=True)
        for stage in ['baseline', *[s for p in info['points'] for s in [p,'restored-'+p]]]:
            variant=stage if stage in info['points'] else 'baseline'
            plan={'argv':[PYTHON,str(meta/'command.py'),'cargo','test','-p','durio-desktop','--bin','durio-desktop',
                '--message-format=json',info['fqn'],'--','--exact','--color','never','--test-threads=1','--show-output'],
                'parser':'cargo','phase':'mutant' if stage in info['points'] else 'green','inputs':sorted([*inputs,meta.name+'/scopes/'+case+'.json']),
                'expectedTests':[info['fqn']],'timeoutMs':2147483647,
                'environment':f'macOS arm64; product {pin}; reused private frozen Node26.13/Pi1.4 closure with historical installation-lock limitation; exact {case}; same argv/input/environment per FQN group; synthetic account home/TLS only; native TestProcesses; panic-safe FIFO/lane release then normal product stop/shutdown before PID/start read-only audit and business assertions; no extra cleanup; controller-v2 with immutable semantic scope / per-output raw dynamic lease; Popen900s, outer max; timeout/signal/compile/drift/resource failure INVALID; independent root sole lease and >=4GiB per new build required.'}
            path=out/'plans'/case/(stage+'.json');dump(path,plan); output=case_root/(stage+'-1')
            command=[PYTHON,'-B',str(meta/'execute_one.py'),str(path),str(output)]
            if stage!='baseline': command+=['--baseline',str(case_root/'baseline-1/receipt.json'),'--baseline-audit',str(case_root/'baseline.audit.json')]
            commands.append({'case':case,'stage':stage,'variant':variant,'fqn':info['fqn'],'plan':str(path),
                'cwd':str(worker),'command':command,'audit_command':[PYTHON,'-B',str(meta/'audit.py'),str(meta/'binding.json'),
                info['fqn'],str(output/'receipt.json'),'restored' if stage.startswith('restored-') else stage,str(case_root/(stage+'.audit.json'))],
                'restored_execution_is_conditional_fallback':stage.startswith('restored-')})
        for point in info['points']:
            if info.get('compile_only'): continue
            row=next(row for row in rows if row['ledger_id']==point); comparison=out/'comparisons'/(point+'.json')
            dump(comparison,{'baseline':str(case_root/'baseline-1/receipt.json'),'mutant':str(case_root/(point+'-1/receipt.json')),
                'changedInputs':[row['file']],'failureContains':[info['diagnostic']]})
            comparisons.append({'point':point,'case':case,'cwd':str(worker),'single_patch':str(out/'mutants'/(point+'.diff')),
                'baseline_target_sha256_after_restore':row['original_file_sha256'],
                'command':[str(Path(runtime['frozen_root'])/'apps/desktop/sidecars/node/bin/node'),
                    str(worker/'scripts/agent-checks/evidence.mjs'),'compare',str(comparison),str(case_root/(point+'.comparison.json'))],
                'preconditions':['same exact FQN valid PASS baseline and artifact/resource audit','single-point artifact/resource audit',
                    'exact restoration identity plus still-applicable deterministic PASS reference or affected restored execution',
                    'same-target business failure-cause review; no timeout/compile/resource invalid K']})
    dump(out/'commands.json',{'automatic_queue':False,'runtime_authorized':False,'commands':commands,'comparisons':comparisons,
        'first_group':'wire-first','first_step':'baseline only, after root exact-FQN sole-window authorization',
        'baseline_reuse':'one accepted PASS per identical FQN/applicability key serves the points in that group',
        'restore_reuse':'record exact restoration then reference still-applicable deterministic PASS; restored plans are conditional fallback, never fake new receipts',
        'stop':'first INVALID or baseline failure stops its group; actual failure-cause review required; old originals never overwritten'})
