#!/usr/bin/env python3
# 手工变异：在工作区施加一处替换、以 jobs-all-mutant 计划运行 check:evidence、恢复原字节并 touch（防 cargo 用旧产物）。
# 用法：manual-mutant.py NAME FILE OLD NEW
import hashlib, os, subprocess, sys, pathlib
name, file, old, new = sys.argv[1:5]
D = '.scratch/durio-macos-v1/deliveries/66-background-job-handoff'
src = pathlib.Path(file).read_bytes()
assert src.count(old.encode()) == 1, 'the original must occur exactly once'
before = hashlib.sha256(src).hexdigest()
pathlib.Path(f'{D}/checks/manual-mutants/{name}.txt').write_text(f'file: {file}\nold: {old}\nnew: {new}\nsha256 before: {before}\n')
try:
    pathlib.Path(file).write_bytes(src.replace(old.encode(), new.encode()))
    subprocess.run(['pnpm', 'check:evidence', 'run', f'{D}/plans/jobs-hitl-mutant.json', f'{D}/checks/mutant-{name}'])
finally:
    pathlib.Path(file).write_bytes(src)
    os.utime(file)
assert hashlib.sha256(pathlib.Path(file).read_bytes()).hexdigest() == before
print('restored', before)
