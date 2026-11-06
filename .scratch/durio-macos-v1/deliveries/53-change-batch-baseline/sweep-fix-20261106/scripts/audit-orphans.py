"""只盘点 PPID 1 的进程，不发信号；无法读取 cwd 的进程不推断归属。"""
from datetime import datetime, timezone
import json
from pathlib import Path
import subprocess
import sys

root = Path(__file__).resolve().parents[6]
rows = []
for line in subprocess.check_output(['ps', '-axo', 'pid=,ppid=,lstart=,command='], text=True).splitlines():
    fields = line.split(None, 7)
    if len(fields) == 8 and fields[1] == '1':
        rows.append({'pid': int(fields[0]), 'started': ' '.join(fields[2:7]), 'command': fields[7]})
pids = ','.join(str(row['pid']) for row in rows)
cwds = {}
if pids:
    result = subprocess.run(['lsof', '-n', '-P', '-a', '-p', pids, '-d', 'cwd', '-Fpn'], capture_output=True, text=True)
    pid = None
    for line in result.stdout.splitlines():
        if line.startswith('p'):
            pid = int(line[1:])
        elif line.startswith('n') and pid is not None:
            cwds[pid] = line[1:]
owned = []
argument_matches = []
for row in rows:
    row['cwd'] = cwds.get(row['pid'])
    if row['cwd'] is not None and (row['cwd'] == str(root) or row['cwd'].startswith(str(root) + '/')):
        owned.append(row)
    elif str(root) in row['command']:
        argument_matches.append(row)
report = {
    'time': datetime.now(timezone.utc).isoformat(),
    'root': str(root),
    'ppid1Checked': len(rows),
    'cwdUnreadable': sum(row['pid'] not in cwds for row in rows),
    'ownedByCwd': owned,
    'argumentMatchesWithoutOwnedCwd': argument_matches,
    'signalsSent': [],
}
Path(sys.argv[1]).write_text(json.dumps(report, ensure_ascii=False, indent=2) + '\n')
print(json.dumps(report, ensure_ascii=False))
