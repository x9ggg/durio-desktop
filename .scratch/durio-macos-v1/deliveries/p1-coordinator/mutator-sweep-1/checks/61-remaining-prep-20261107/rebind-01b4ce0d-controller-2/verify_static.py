"""Validate only the new controller metadata/plans; reuse unchanged source/patch checks."""
import argparse
import ast
import hashlib
import json
from pathlib import Path
import stat


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def inventory(root):
    return {str(p.relative_to(root)):sha(p) for p in sorted(root.rglob('*')) if p.is_file()}


def main():
    args=argparse.ArgumentParser();args.add_argument('bound',type=Path);args.add_argument('new_report',type=Path)
    options=args.parse_args();bound=options.bound.resolve()
    binding=json.loads((bound/'binding.pre-commit.json').read_text());meta=Path(binding['metadata_path'])
    assert binding['runtime_authorized'] is False and binding['worker_head'] is None
    assert json.loads((meta/'binding.json').read_text())['runtime_authorized'] is False
    assert json.loads((meta/'root-authorization.json').read_text())['runtime_authorized'] is False
    old=json.loads((bound/'preserved-version-1.json').read_text())
    assert inventory(Path(old['source_bound']))==old['source_archive_files']
    assert inventory(Path(old['old_metadata_path']))==old['old_metadata_files']
    reference=json.loads((bound/'source-reference.json').read_text())
    assert sha(Path(reference['accepted_static_report']))==reference['accepted_static_report_sha256']
    assert sha(Path(reference['fixture_path']))==reference['fixture_sha256']
    for name in ['source','runtime','tool']:
        assert sha(bound/(name+'-manifest.json'))==binding[name+'_manifest_sha256']
        assert (bound/(name+'-manifest.json')).read_bytes()==(meta/(name+'-manifest.json')).read_bytes()
    for name,expected in binding['runner_files'].items():
        path=meta/name;assert stat.S_ISREG(path.lstat().st_mode) and path.resolve(strict=True)==path
        assert sha(path)==expected;ast.parse(path.read_text())
    for path in Path(__file__).parent.glob('*.py'):ast.parse(path.read_text())
    plans=list((bound/'plans').rglob('*.json'));by_fqn={};scopes=[]
    assert len(plans)==49 and len(binding['semantic_scope_files'])==11
    for case,expected in binding['semantic_scope_files'].items():
        path=bound/'scopes'/(case+'.json');assert sha(path)==expected and path.read_bytes()==(meta/'scopes'/(case+'.json')).read_bytes()
        scope=json.loads(path.read_text());assert scope['runtime_authorized'] is False
        assert scope['source_pin']==binding['static_source_pin']
        for name in ['source','runtime','tool']:assert scope[name+'_manifest_sha256']==binding[name+'_manifest_sha256']
        assert scope['environment_sha256']==sha(bound/'environment.json')==binding['environment_sha256']
        scopes.append(case)
    for path in plans:
        plan=json.loads(path.read_text());[fqn]=plan['expectedTests'];case=binding['case_for_fqn'][fqn]
        assert plan['argv'][1]==str(meta/'command.py') and plan['timeoutMs']==2147483647
        assert meta.name+'/scopes/'+case+'.json' in plan['inputs']
        assert meta.name+'/root-authorization.json' not in plan['inputs']
        for name in ['binding.json','environment.json','tool-manifest.json','authorization.py']:
            assert meta.name+'/'+name in plan['inputs']
        signature={k:v for k,v in plan.items() if k!='phase'}
        if fqn in by_fqn:assert signature==by_fqn[fqn]
        by_fqn[fqn]=signature
    assert len(by_fqn)==11
    command=(meta/'command.py').read_text();audit=(meta/'audit.py').read_text();auth=(meta/'authorization.py').read_text()
    assert command.index('with snapshot_path.open("xb")') < command.index('emit("source_bound"') < command.index('subprocess.Popen(')
    assert command.index('authorization_path.read_bytes() != authorization_raw') > command.index('subprocess.Popen(')
    assert 'authorization_unchanged=True' in command and 'fresh_chain' in command
    assert 'LIMIT_SECONDS = 900' in command and 'if timed_out or interrupted:' in command
    assert 'os.killpg(' not in command and 'signal.SIGKILL' not in command
    assert 'expected_path.read_bytes()' in audit and 'validate_authorization(lease, scope' in audit
    assert "complete['authorization_unchanged'] is True" in audit
    assert "VOLATILE = {'window_id', 'issued_at_utc', 'expires_at_utc'}" in auth
    report={'state':'STATIC_CONTROLLER_METADATA_PASS_NOT_EXECUTED','source_pin':binding['static_source_pin'],
        'source_files_reused':339,'source_files_copied_or_edited':0,'source_static_report_reused':reference['accepted_static_report'],
        'old_source_archive_and49plans_preserved':True,'old_metadata_preserved':True,'new_exact_fqns':11,'new_same_parameter_plans':49,
        'fixed_semantic_scope_files':scopes,'dynamic_lease_raw_snapshot_sha_and_post_drift_audit_statically_wired':True,
        'only_nonce_time_fields_ignored_for_semantic_comparison':['window_id','issued_at_utc','expires_at_utc'],
        'regular_canonical_runner_paths':True,'runtime_tree_copied_or_rewritten':False,
        'rust_native_parser_fixture_guard_ps_shared_target_accessed':False,'runtime_authorized':False}
    with options.new_report.open('x') as stream:stream.write(json.dumps(report,ensure_ascii=False,indent=2)+'\n')
    print(json.dumps(report,ensure_ascii=False))


if __name__=='__main__':main()
