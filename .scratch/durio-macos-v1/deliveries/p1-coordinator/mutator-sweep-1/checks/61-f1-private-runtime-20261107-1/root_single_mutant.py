"""Run one root-selected point after the independently reviewed fresh baseline; always restore source."""
from pathlib import Path
import datetime
import hashlib
import json
import os
import subprocess
import sys

A=Path(__file__).resolve().parent
E=A/'execution-root-1'
W=Path('/Users/nineofour/.codex/worktrees/durio-p1-61-f1-measurement/Durio-desktop/target/mutation-workers/61-f1-current')
point=sys.argv[1]
assert point in ['r30','r32','r33','r34']
row=next(x for x in json.loads((A/'source-map.json').read_text())['rows'] if x['ledger_id']==point)
source=W/row['file']; original=source.read_bytes(); sha=lambda b:hashlib.sha256(b).hexdigest()
assert sha(original)==row['original_file_sha256']
start,end=row['byte_range']; assert original[start:end]==row['original_token'].encode()
mutant=original[:start]+row['replacement_token'].encode()+original[end:]
assert sha(mutant)==row['mutant_file_sha256']
assert not (E/(point+'-1')).exists()
baseline=E/'baseline-1/receipt.json'; baseline_audit=E/'baseline.audit.json'
checked=json.loads(baseline_audit.read_text()); assert checked['state']=='RESOURCE_VALID' and checked['test_verdict']=='PASS'
assert sha(baseline.read_bytes())==checked['receipt_sha256']
env={**os.environ,**json.loads((E/'execution-environment.json').read_text())}
python='/Users/nineofour/.local/share/uv/tools/mutator/bin/python'
node=str(W/'apps/desktop/sidecars/node/bin/node')
auth={'at':datetime.datetime.now(datetime.timezone.utc).isoformat(),'worker_head':checked['receipt_git']['head'],'exclusive_target_window':True,'synthetic_tls_scope_resolved':True,'authorized_variants':[point],'state':'ROOT_SINGLE_MUTANT_AFTER_REVIEWED_PASS_BASELINE','scope':point,'baselineReceiptSha256':checked['receipt_sha256']}
(W/'.measurement-f1/root-authorization.json').write_text(json.dumps(auth,indent=2)+'\n')
(E/(point+'-authorization.json')).write_text(json.dumps(auth,indent=2)+'\n')
result={'point':point,'startedAt':datetime.datetime.now(datetime.timezone.utc).isoformat(),'source':row,'plannedDiffSha256':sha((A/f'mutants/{point}.diff').read_bytes())}
assert result['plannedDiffSha256']==row['diff_sha256']
try:
 source.write_bytes(mutant)
 with (E/(point+'.driver.stdout.txt')).open('wb') as out,(E/(point+'.driver.stderr.txt')).open('wb') as err:
  r=subprocess.run([python,'-B',str(A/'execute_one.py'),point,str(E/(point+'-1')),'--baseline-receipt',str(baseline),'--baseline-audit',str(baseline_audit)],env=env,cwd=W,stdout=out,stderr=err)
 result['driverExit']=r.returncode
 receipt=E/(point+'-1')/'receipt.json'; audit=E/(point+'.audit.json')
 r=subprocess.run([python,'-B',str(A/'audit.py'),str(receipt),point,str(audit)],env=env,cwd=W,capture_output=True,text=True)
 (E/(point+'.audit.stdout.txt')).write_text(r.stdout);(E/(point+'.audit.stderr.txt')).write_text(r.stderr)
 result['auditExit']=r.returncode
 if r.returncode==0:
  comparison=E/(point+'.comparison.json')
  comparison.write_text(json.dumps({'baseline':str(baseline),'mutant':str(receipt),'changedInputs':[row['file']],'failureContains':['61 F1 real edit keeps the read identity and reports the actual changed file']},indent=2)+'\n')
  r=subprocess.run([node,str(W/'scripts/agent-checks/evidence.mjs'),'compare',str(comparison),str(E/(point+'.compare.json'))],env=env,cwd=W,capture_output=True,text=True)
  (E/(point+'.compare.stdout.txt')).write_text(r.stdout);(E/(point+'.compare.stderr.txt')).write_text(r.stderr)
  result['compareExit']=r.returncode
finally:
 source.write_bytes(original)
 assert sha(source.read_bytes())==row['original_file_sha256']
 result['sourceRestoredSha256']=sha(source.read_bytes());result['finishedAt']=datetime.datetime.now(datetime.timezone.utc).isoformat()
 (E/(point+'.driver-result.json')).write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n')
print(json.dumps({k:v for k,v in result.items() if k!='source'},ensure_ascii=False))
