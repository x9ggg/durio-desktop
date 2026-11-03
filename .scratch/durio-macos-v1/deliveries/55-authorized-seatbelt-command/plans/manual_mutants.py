import json, os, subprocess, sys, pathlib
wt = sys.argv[1]; D = sys.argv[2]; plan_path = sys.argv[3]; mutants = json.load(open(sys.argv[4]))
plan = json.load(open(plan_path))
plan['phase'] = 'mutant'
mplan = os.path.join(D, 'plans', os.path.basename(plan_path).replace('.json', '-mutant.json'))
json.dump(plan, open(mplan, 'w'), ensure_ascii=False, indent=2)
results = {}
for m in mutants:
    path = os.path.join(wt, m['file'])
    original = open(path).read()
    assert original.count(m['old']) == 1, m['id']
    open(path, 'w').write(original.replace(m['old'], m['new']))
    pathlib.Path(path).touch()
    out = os.path.join(D, 'checks', 'manual-mutants', m['id'])
    try:
        subprocess.run(['node', 'scripts/agent-checks/evidence.mjs', 'run', mplan, out], cwd=wt, capture_output=True)
    finally:
        open(path, 'w').write(original)
        pathlib.Path(path).touch()
    cmp = {'baseline': os.path.join(D, 'checks', 'manual-mutants', m['baseline'], 'receipt.json'),
           'mutant': os.path.join(out, 'receipt.json'),
           'changedInputs': [m['file']], 'failureContains': m['failureContains']}
    cpath = os.path.join(out + '-comparison.json')
    json.dump(cmp, open(cpath, 'w'), ensure_ascii=False, indent=2)
    r = subprocess.run(['node', 'scripts/agent-checks/evidence.mjs', 'compare', cpath, out + '-report.json'], cwd=wt, capture_output=True, text=True)
    results[m['id']] = r.stdout.strip()[-300:]
    print(m['id'], results[m['id']], flush=True)
