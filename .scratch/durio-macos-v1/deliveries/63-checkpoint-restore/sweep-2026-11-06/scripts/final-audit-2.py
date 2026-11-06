"""只读核对原证据、产品源码和本树 PPID1 cwd；本脚本不发送任何信号。"""
import hashlib
import json
from pathlib import Path
import subprocess

W = Path.cwd().resolve()
O = W / '.scratch/durio-macos-v1/deliveries/63-checkpoint-restore/sweep-2026-11-06'
manifest = json.loads((O / 'original-evidence-manifest.json').read_text())
changes = []
for item in manifest:
    p = W / item['path']
    if not p.is_file() or p.stat().st_size != item['size'] or hashlib.sha256(p.read_bytes()).hexdigest() != item['sha256']:
        changes.append(item['path'])
products = []
final_expected = {item['file']: item['sha256'] for item in json.loads((O / 'checks/final-unmutated-source-3.json').read_text())['files']}
for item in json.loads((O / 'source-applicability.json').read_text())['files']:
    digest = hashlib.sha256((W / item['file']).read_bytes()).hexdigest()
    products.append({'file': item['file'], 'sha256': digest, 'initialSha256': item['currentSha256'], 'expectedFinalSha256': final_expected[item['file']], 'restored': digest == final_expected[item['file']]})
ps = subprocess.run(['ps', '-axo', 'pid=,ppid=,lstart=,stat=,comm='], capture_output=True, text=True, check=True)
orphans = {}
for line in ps.stdout.splitlines():
    parts = line.split(None, 8)
    if len(parts) == 9 and parts[1] == '1':
        orphans[int(parts[0])] = {'started': ' '.join(parts[2:7]), 'state': parts[7], 'command': parts[8]}
cwds = {}
lsof = subprocess.run(['lsof', '-n', '-a', '-p', ','.join(map(str, orphans)), '-d', 'cwd', '-Fpn'], capture_output=True, text=True)
pid = None
for line in lsof.stdout.splitlines():
    if line.startswith('p'):
        pid = int(line[1:])
    elif line.startswith('n') and pid is not None:
        cwds[pid] = line[1:]
owned = []
for pid, cwd in cwds.items():
    if cwd == str(W) or cwd.startswith(str(W) + '/'):
        owned.append(dict(pid=pid, cwd=cwd, **orphans[pid]))
report = {'oldEvidenceFiles': len(manifest), 'changedOldEvidence': changes, 'products': products,
          'visiblePpid1': len(orphans), 'readablePpid1Cwds': len(cwds), 'worktreePpid1': owned,
          'signalsSent': [], 'scope': 'cwd inventory only; candidates require separate ownership confirmation before any PID TERM'}
path = O / 'checks/final-audit-2.json'
assert not path.exists()
path.write_text(json.dumps(report, ensure_ascii=False, indent=2) + '\n')
print(json.dumps(report, ensure_ascii=False))
assert not changes and all(item['restored'] for item in products)
