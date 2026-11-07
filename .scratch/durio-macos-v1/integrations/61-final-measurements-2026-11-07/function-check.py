from pathlib import Path
import json,re,difflib,hashlib,subprocess
INT=Path('/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop');SRC=Path('/Users/nineofour/.codex/worktrees/durio-p1-61-remaining-prep/Durio-desktop');T=Path(__file__).parent;B=Path('.scratch/durio-macos-v1/deliveries/p1-coordinator/mutator-sweep-1/checks/61-remaining-prep-20261107');P=B/'bound-extension-01b4ce0d-controller-2-preflight-1';M=json.loads((SRC/P/'source-map.json').read_text());S=json.loads((SRC/P/'source-manifest.json').read_text());sha=lambda x:hashlib.sha256(x).hexdigest()
def func(b,n):
 lines=b.decode().splitlines(keepends=True);start=next(i for i,l in enumerate(lines) if re.match(r'^    (?:pub(?:\([^)]*\))? )?(?:async )?fn '+n+r'\(',l));end=next(i for i in range(start+1,len(lines)) if lines[i].rstrip()=='    }');return ''.join(lines[start:end+1]).encode(),start+1
rows=[];points=[];seen=set()
for m in M['rows']:
 if m['ledger_id']=='r29':continue
 p=m['file'];archive=SRC/B/'bound-extension-01b4ce0d-1/sources/after'/p
 fixture=archive.read_bytes() if archive.exists() else subprocess.check_output(['git','show',S['source_pin']+':'+p],cwd=INT)
 assert sha(fixture)==m['original_file_sha256']==S['after'][p]['sha256']
 a,z=m['byte_range'];assert fixture[a:z].decode()==m['original_token'];mut=fixture[:a]+m['replacement_token'].encode()+fixture[z:];assert sha(mut)==m['mutant_file_sha256']==S['variants'][m['ledger_id']][p]
 fa,fz=m['function_byte_range'];assert sha(fixture[fa:fz])==m['original_function_sha256'];assert sha(mut[fa:fz+(len(mut)-len(fixture))])==m['mutant_function_sha256']
 points.append({'point':m['ledger_id'],'file':p,'function':m['form'],'measurement_function_sha256':m['original_function_sha256'],'single_token_mutation_matches_frozen_variants':True,'diff_sha256':m['diff_sha256']})
 k=(p,m['form'])
 if k in seen:continue
 seen.add(k);current=(INT/p).read_bytes();pf,line=func(current,m['form']);ff,_=func(fixture,m['form']);diff=''.join(difflib.unified_diff(pf.decode().splitlines(True),ff.decode().splitlines(True),fromfile='INT-product-function',tofile='measurement-cfg-test-function'))
 if diff:print(m['form'],diff)
 rows.append({'file':p,'function':m['form'],'INT_line':line,'INT_product_function_sha256':sha(pf),'measurement_function_sha256':sha(ff),'exact_function_equal':pf==ff,'measurement_observer_diff':diff,'INT_entire_file_equals_product_pin':True,'measurement_source_from_archive':str(archive.relative_to(SRC)) if archive.exists() else 'unchanged '+S['source_pin']+':'+p})
report={'state':'PASS','method':'Read-only function/token and archive-byte applicability; no compile, fixture, worker or runtime execution.','functions':rows,'active_points':points,'independent_point_count':len(points),'limit':'The production target files remain exactly at 01b4ce0d. Measurement adds cfg(test) read-only observers in receive_tool/until_result_may_go and file-result capture outside these target functions. The separate 55 probe change has its own accepted BEFORE/AFTER/full evidence; this does not measure the complete newer INT tree.'}
(T/'function-applicability.json').write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n');print('functions',len(rows),'active token mappings',len(points))
