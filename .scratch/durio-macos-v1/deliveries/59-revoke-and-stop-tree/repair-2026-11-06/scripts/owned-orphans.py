#!/usr/bin/env python3
"""只读列出本树 cwd 下、PPID=1 的进程；不发送任何信号。"""
import json
from pathlib import Path
import subprocess
import sys
root = str(Path.cwd())
rows = []
for line in subprocess.check_output(['ps','-axo','pid=,ppid=,pgid=,lstart=,command='], text=True).splitlines():
    fields = line.split(None, 8)
    if len(fields) == 9 and fields[1] == '1':
        rows.append({'pid':int(fields[0]),'ppid':1,'pgid':int(fields[2]),'started':' '.join(fields[3:8]),'command':fields[8]})
if rows:
    output = subprocess.run(['/usr/sbin/lsof','-a','-p',','.join(str(row['pid']) for row in rows),'-d','cwd','-Fpn'],capture_output=True,text=True).stdout
    cwd, pid = {}, None
    for line in output.splitlines():
        if line.startswith('p'):
            pid = int(line[1:])
        elif line.startswith('n'):
            cwd[pid] = line[1:]
    rows = [dict(row,cwd=cwd[row['pid']]) for row in rows if cwd.get(row['pid'],'').startswith(root)]
text = json.dumps({'worktree':root,'owned_cwd_orphans':rows},ensure_ascii=False,indent=2)+'\n'
if len(sys.argv)>1:
    Path(sys.argv[1]).write_text(text)
print(text,end='')
