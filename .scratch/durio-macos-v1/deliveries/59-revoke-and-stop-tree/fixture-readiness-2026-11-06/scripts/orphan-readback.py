from pathlib import Path
from datetime import datetime, timezone
import json, subprocess, sys
root=Path.cwd()
out=root/(sys.argv[1] if len(sys.argv)>1 else '.scratch/durio-macos-v1/deliveries/59-revoke-and-stop-tree/fixture-readiness-2026-11-06/checks/orphans-after-fullhook.json')
assert not out.exists()
ps=subprocess.check_output(['/bin/ps','-axo','pid=,ppid=,lstart=,comm='],text=True)
processes={}
for line in ps.splitlines():
    fields=line.strip().split(None,7)
    if len(fields)<8: continue
    pid,ppid=int(fields[0]),int(fields[1])
    if ppid==1 and pid>0:
        processes[pid]={'pid':pid,'ppid':ppid,'startTime':' '.join(fields[2:7]),'command':fields[7]}
command=['/usr/sbin/lsof','-a','-p',','.join(map(str,processes)),'-d','cwd','-Fn']
result=subprocess.run(command,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True) if processes else None
current=None
cwd={}
if result:
    for line in result.stdout.splitlines():
        if line.startswith('p'): current=int(line[1:])
        if line.startswith('n') and current is not None: cwd[current]=line[1:]
def inside(value): return value==str(root) or value.startswith(str(root)+'/')
matched=[]
for pid,process in processes.items():
    process['cwd']=cwd.get(pid)
    if inside(process['command']) or (process['cwd'] and inside(process['cwd'])): matched.append(process)
record={'at':datetime.now(timezone.utc).isoformat(),'worktree':str(root),'scope':'read-only PPID=1, positive PID, command path or cwd under this worktree','matched':matched,'matchedCount':len(matched),'signalsSent':[],'cleanup':'none','lsofExitCode':result.returncode if result else None}
out.write_text(json.dumps(record,ensure_ascii=False,indent=2)+'\n')
print(json.dumps(record,ensure_ascii=False))
