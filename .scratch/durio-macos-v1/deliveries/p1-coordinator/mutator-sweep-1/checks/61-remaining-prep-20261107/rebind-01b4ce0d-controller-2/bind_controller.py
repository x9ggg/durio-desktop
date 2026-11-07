"""Bind a new controller/plan version to the unchanged339-source worker and old closure.

No source/runtime copies, fixtures, compiler, native parser, ps, signals or shared cache.
The original source/49-plan archive and metadata remain byte-for-byte untouched.
"""
import argparse
import ast
import hashlib
import json
from pathlib import Path
import subprocess
import plans

TEMPLATES = Path(__file__).resolve().parent


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def write(path, raw):
    path.parent.mkdir(parents=True,exist_ok=True)
    with path.open('xb') as stream: stream.write(raw)


def dump(path,value):
    write(path,(json.dumps(value,ensure_ascii=False,indent=2)+'\n').encode())


def inventory(root):
    return {str(p.relative_to(root)):sha(p.read_bytes()) for p in sorted(root.rglob('*')) if p.is_file()}


def main():
    args=argparse.ArgumentParser()
    args.add_argument('source_bound',type=Path)
    args.add_argument('new_bound',type=Path)
    options=args.parse_args()
    old=options.source_bound.resolve(); out=options.new_bound.resolve()
    base=json.loads((old/'binding.pre-commit.json').read_text()); worker=Path(base['worker_path'])
    meta=worker/'.measurement-61-v2'; old_meta=worker/'.measurement-61'
    assert not out.exists() and not meta.exists()
    preserved={'source_bound':str(old),'source_archive_files':inventory(old),
        'old_metadata_path':str(old_meta),'old_metadata_files':inventory(old_meta)}
    out.mkdir(parents=True); meta.mkdir()
    dump(out/'preserved-version-1.json',preserved)
    for name in ['source-manifest.json','runtime-manifest.json','tool-manifest.json','source-map.json',
                 'environment.json','short-tmp-identity.json','cases.json']:
        raw=(old/name).read_bytes(); write(out/name,raw); write(meta/name,raw)
    cases=json.loads((out/'cases.json').read_text()); source=json.loads((out/'source-manifest.json').read_text())
    runtime=json.loads((out/'runtime-manifest.json').read_text()); rows=json.loads((out/'source-map.json').read_text())['rows']
    runners=['command.py','audit.py','execute_one.py','runtime_manifest.py','authorization.py']
    for name in runners:
        ast.parse((TEMPLATES/name).read_text()); write(meta/name,(TEMPLATES/name).read_bytes())
    binding={**base,'metadata_path':str(meta),'worker_head':None,'runtime_authorized':False,
        'root_scope_reviewed':False,'compiler_cache_preflight':None,'controller_revision':'v2-fixed-scope-raw-dynamic-lease',
        'environment_sha256':sha((out/'environment.json').read_bytes()),
        'execution_root':str(out/'execution-root-1'),'root_authorization_path':str(meta/'root-authorization.json'),
        'runner_files':{name:sha((meta/name).read_bytes()) for name in runners},
        'semantic_scope_files':{},'shared_dynamic_lease_is_not_a_test_behavior_input':True}
    binding.pop('sole_rust_lease',None)
    for case,info in cases.items():
        scope={'schema_version':1,'case':case,'runtime_authorized':False,'source_pin':base['static_source_pin'],
            'source_manifest_sha256':base['source_manifest_sha256'],'runtime_manifest_sha256':base['runtime_manifest_sha256'],
            'tool_manifest_sha256':base['tool_manifest_sha256'],'environment_sha256':binding['environment_sha256'],
            'authorized_fqns':[info['fqn']],'authorized_variants':['baseline',*info['points']],
            'meaning':'fixed exact-case semantic scope, not an execution grant; same scope across nonce/time-only new windows'}
        path=out/'scopes'/(case+'.json'); dump(path,scope); write(meta/'scopes'/(case+'.json'),path.read_bytes())
        binding['semantic_scope_files'][case]=sha(path.read_bytes())
    dump(out/'binding.pre-commit.json',binding); dump(meta/'binding.json',binding)
    lease={'runtime_authorized':False,'exclusive_target_window':False,'synthetic_tls_scope_resolved':True,
        'source_pin':base['static_source_pin'],'source_manifest_sha256':base['source_manifest_sha256'],
        'runtime_manifest_sha256':base['runtime_manifest_sha256'],'tool_manifest_sha256':base['tool_manifest_sha256'],
        'environment_sha256':binding['environment_sha256'],'semantic_scope_sha256':None,'worker_head':None,
        'authorized_fqns':[],'authorized_variants':[],'window_id':None,'issued_at_utc':None,'expires_at_utc':None}
    dump(out/'root-authorization.template.json',lease);dump(meta/'root-authorization.json',lease)
    plans.PYTHON=json.loads((out/'tool-manifest.json').read_text())['python3']['invocation'];plans.CASES=cases
    plans.generate_plans(out,worker,meta,base['static_source_pin'],source['after'],rows,runtime)
    source_reference={'source_bound':str(old),'source_manifest_sha256':base['source_manifest_sha256'],
        'source_files_reused':len(source['after']),'source_files_copied_or_edited':0,
        'fixture_path':str(old/'fixture.diff'),'fixture_sha256':base['fixture_sha256'],
        'single_point_patch_root':str(old/'mutants'),'old339_and49_plan_archive_preserved':True,
        'accepted_static_report':str(old.parent/'static-verify-01b4ce0d-1.json'),
        'accepted_static_report_sha256':sha((old.parent/'static-verify-01b4ce0d-1.json').read_bytes()),
        'static_source_patch_conclusions_rechecked_only_if_input_drift':True,
        'runtime_tree_copied_or_rewritten':False,'runtime_authorized':False}
    dump(out/'source-reference.json',source_reference)
    commands=json.loads((out/'commands.json').read_text())
    # Every new comparison retains the original single-point patch; no new source mutation is prepared.
    for entry in commands['comparisons']:
        entry['single_patch']=str(old/'mutants'/(entry['point']+'.diff'))
    # This new version has not been frozen yet; the generated command index is finalized once here.
    (out/'commands.json').write_text(json.dumps(commands,ensure_ascii=False,indent=2)+'\n')
    assert inventory(old)==preserved['source_archive_files']
    assert inventory(old_meta)==preserved['old_metadata_files']
    print(json.dumps({'out':str(out),'metadata':str(meta),'source_worker':str(worker),
        'source_files_copied':0,'source_files_reused':len(source['after']),'groups':len(cases),'plans':len(commands['commands']),
        'runtime_authorized':False}))


if __name__=='__main__':
    main()
