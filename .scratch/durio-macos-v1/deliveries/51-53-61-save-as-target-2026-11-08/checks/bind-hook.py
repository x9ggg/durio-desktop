import hashlib,json,re,subprocess,sys
from pathlib import Path

root = Path.cwd()
evidence = Path(sys.argv[1])
label = sys.argv[2] if len(sys.argv) > 2 else 'final-hook'
def sha(file):
    with Path(file).open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()
def git(*args):
    return subprocess.check_output(['git',*args], text=True).strip()
log = (evidence/f'{label}.stderr.txt').read_text()
compiler = [json.loads(line) for line in (evidence/f'{label}-rustc.jsonl').read_text().splitlines()]
test = Path(re.findall(r'Running unittests .*?\((/[^\n]*?/deps/durio_desktop-[a-f0-9]+)\)', log)[-1])
supervisor = test.parent.parent/'durio-supervisor'
desktop_row = next(row for row in reversed(compiler) if str(test) in row.get('binaries',{}))
sup_hash = sha(supervisor)
supervisor_row = next(row for row in reversed(compiler)
                      if row['crate']=='durio_supervisor' and row['source'].endswith('/main.rs')
                      and sup_hash in row.get('binaries',{}).values())
assert desktop_row['instrumentationFlags']==['-C','instrument-coverage']
assert desktop_row['binaries'][str(test)]==sha(test)
def binary(path, row):
    assert Path(row['source']).is_relative_to(root)
    bindings = {}
    for kind, crate in (('externPlatform','durio_platform'),('externProtocol','durio_protocol')):
        linked = row[kind]
        linked_row = next((report for report in reversed(compiler) if report['crate']==crate
                           and report.get('libraryArtifacts',{}).get(linked['path'])==linked['sha256']), None)
        assert linked['sha256']==sha(linked['path'])
        assert linked_row is not None, f"unclear source for {linked['path']}"
        for source, digest in linked_row['sources'].items():
            assert sha(root/source)==digest
        bindings[crate] = linked|{'source':linked_row['source']}
    for source,digest in row['sources'].items():
        assert sha(root/source)==digest
    return {'path':str(path),'sha256':sha(path),'source':row['source'],'instrumentationFlags':row['instrumentationFlags'],**bindings}
passed = failed = ignored = 0
for p,f,i in re.findall(r'^test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;',log,re.M):
    passed += int(p)
    failed += int(f)
    ignored += int(i)
node = {}
for key,pattern in (('desktop',r'apps/desktop test: ℹ pass (\d+)'),('gateway',r'packages/gateway test: ℹ pass (\d+)'),('scripts',r'^ℹ pass (\d+)')):
    node[key] = int(re.findall(pattern,log,re.M)[-1])
artifact_names=[f'{label}.{extension}' for extension in ('stdout.txt','stderr.txt','exit')]+[f'{label}-rustc.jsonl',f'{label}-input.txt']
out = {'commit':git('rev-parse','HEAD'),'tree':git('rev-parse','HEAD^{tree}'),'desktop':binary(test,desktop_row),'supervisor':binary(supervisor,supervisor_row),'rust':dict(passed=passed,failed=failed,ignored=ignored),'node':node,'artifacts':{name:sha(evidence/name) for name in artifact_names}}
assert failed==0 and (evidence/f'{label}.exit').read_text().strip()=='0'
assert f"stagedTree={out['tree']}" in (evidence/f'{label}-input.txt').read_text()
(evidence/f'{label}-binding.json').write_text(json.dumps(out,indent=2)+'\n')
