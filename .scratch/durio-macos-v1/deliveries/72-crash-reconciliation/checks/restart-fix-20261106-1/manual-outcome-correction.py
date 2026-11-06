from pathlib import Path
import importlib.util
import json
import subprocess

BASE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location('manual', BASE/'manual-mutations.py')
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)


def compare(name, mutant, diagnostics):
    plan = {'baseline': str(BASE/'manual-baseline/receipt.json'), 'mutant': str(BASE/f'{mutant}/receipt.json'), 'changedInputs': [m.SOURCE], 'failureContains': diagnostics}
    m.write_json(BASE/'plans'/f'{name}.json', plan)
    result = subprocess.run(['node', str(m.ENGINE), 'compare', str(BASE/'plans'/f'{name}.json'), str(BASE/f'{name}.json')], cwd=m.ROOT, text=True, capture_output=True)
    (BASE/f'{name}.runner.txt').write_text(result.stdout+result.stderr)
    print(result.stdout.strip(), flush=True)
    assert json.loads((BASE/f'{name}.json').read_text())['verdict'] == 'KILLED'


# The first mutant is rejected by the schema's existing exit/state CHECK. Its actual
# failure is the recovery transaction failing and therefore not rebuilding the writer.
compare('compare-outcome-preserved-2', 'manual-outcome-preserved', ['the real exit stays recorded and the UI says pending, but restart released Workspace writes'])
source = m.COPY/m.SOURCE
original = source.read_text()
before = "WHERE state = 'running' AND (handed_over_at IS NOT NULL OR process_leader IS NOT NULL)\","
after = "WHERE (state = 'running' OR json_extract(collection, '$.state') = 'pending') AND (handed_over_at IS NOT NULL OR process_leader IS NOT NULL)\","
assert original.count(before) == 1
mutant = original.replace(before, after)
# Also clear the paired exit columns so the CHECK accepts the deliberately wrong
# outcome; the real-exit behavior assertion must now detect the loss directly.
head = "UPDATE tool_call SET state = 'unknown', detail = ?2, ended_at = ?1,"
assert mutant.count(head) == 1
mutant = mutant.replace(head, "UPDATE tool_call SET state = 'unknown', exit_code = NULL, signal = NULL, detail = ?2, ended_at = ?1,")
source.write_text(mutant)
(BASE/'manual-outcome-overwrite.diff.txt').write_text(subprocess.run(['diff','-u',str(m.ROOT/m.SOURCE),str(source)],capture_output=True,text=True).stdout)
try:
    m.run_plan('manual-outcome-overwrite', 'mutant')
    compare('compare-outcome-overwrite', 'manual-outcome-overwrite', ['assertion `left == right` failed', 'Unknown', 'exit_code: 5'])
finally:
    source.write_text(original)
    source.touch()
restored = m.run_plan('manual-restored-2', 'green')
assert restored['verdict'] == 'PASS'
summary = json.loads((BASE/'manual-summary.json').read_text())
summary['originalInvalidPreserved'] = 'compare-outcome-preserved.json'
summary['correctedOutcomeComparison'] = json.loads((BASE/'compare-outcome-preserved-2.json').read_text())
summary['directOutcomeOverwrite'] = json.loads((BASE/'compare-outcome-overwrite.json').read_text())
summary['restoredAgain'] = restored['verdict']
summary['sourceUnchangedAgain'] = {name:m.sha(m.ROOT/name) for name in [m.SOURCE,m.REVIEW]} == json.loads((BASE/'manual-copy.json').read_text())['sources']
m.write_json(BASE/'manual-final-summary.json', summary)
