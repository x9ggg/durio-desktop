"""Bind controller v2 without changing fixtures, product sources or private dependencies.

The old bound and saved ignored metadata are immutable inputs. No Cargo/rustc/rustfmt,
process probe, fixture, runtime clone or shared-target access is performed.
"""
import argparse
import difflib
import hashlib
import json
import os
from pathlib import Path
import stat
import subprocess

HERE = Path(__file__).resolve().parent
ARCHIVE = HERE.parent


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def dump(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open('x') as stream:
        stream.write(json.dumps(value, ensure_ascii=False, indent=2) + '\n')


def clone_file(source, target):
    assert source.is_file() and not source.is_symlink() and not target.exists()
    target.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(['/bin/cp', '-c', str(source), str(target)], check=True)
    assert sha(source) == sha(target)


def unchanged(binding, source, runtime):
    worker, base = Path(binding['worker']), Path(runtime['root'])
    for name, expected in source['after'].items():
        path = worker / name
        assert path.is_file() and not path.is_symlink() and sha(path) == expected['sha256'], name
        assert stat.S_IMODE(path.stat().st_mode) == expected['mode'], name
    for name, expected in runtime['files'].items():
        path = base / name
        assert path.is_file() and not path.is_symlink() and sha(path) == expected['sha256'], name
        assert stat.S_IMODE(path.stat().st_mode) == expected['mode'], name
    for item in runtime['links']:
        path = base / item['path']
        assert path.is_symlink() and os.readlink(path) == item['target']
        assert str(path.resolve(strict=True)) == item['realpath']
    for name in runtime['roots']:
        path = worker / name
        assert path.is_symlink() and str(path.resolve(strict=True)) == str(base / name)


def main():
    args = argparse.ArgumentParser()
    args.add_argument('new_bound', type=Path)
    options = args.parse_args()
    out = options.new_bound.resolve()
    assert out.parent == ARCHIVE and not out.exists(), 'new bound only'
    old = ARCHIVE / 'bound-7511556b-3'
    previous = json.loads((old / 'binding.pre-commit.json').read_text())
    source = json.loads((old / 'source-manifest.json').read_text())
    runtime = json.loads((old / 'runtime-manifest.json').read_text())
    meta = Path(previous['worker']) / '.measurement55'
    provenance = json.loads((HERE / 'provenance.json').read_text())
    original_archive = json.loads((ARCHIVE / 'artifact-manifest.json').read_text())
    for name, expected in original_archive['files'].items():
        assert sha(ARCHIVE / name) == expected['sha256'], ('old archive changed', name)
    for name, expected in provenance['saved_metadata'].items():
        assert sha(HERE / 'previous-ignored-metadata' / name) == expected['sha256']
        assert sha(meta / name) == expected['sha256'], ('unexpected current metadata change', name)
    unchanged(previous, source, runtime)
    out.mkdir()
    for name in ['source-manifest.json', 'runtime-manifest.json', 'tool-manifest.json', 'environment.json',
        'short-tmp-identity.json', 'source-map.json', 'fixture.diff']:
        clone_file(old / name, out / name)
    for directory in ['sources', 'mutants']:
        for path in sorted((old / directory).rglob('*')):
            if path.is_file():
                clone_file(path, out / path.relative_to(old))
    binding = dict(previous)
    binding.update({'bound': str(out), 'receipt_head': None, 'controller_version': 2,
        'controller_template_dir': str(HERE), 'outer_evidence_timeout_ms': 2147483647,
        'inner_timeout_seconds': 900, 'inherited_bound': str(old), 'runtime_authorized': False,
        'sole_rust_lease': None, 'compiler_cache_preflight': None,
        'root_authorization_path': str(meta / 'runtime-authorization.json')})
    old_commands = json.loads((old / 'commands.json').read_text())
    first_plan = json.loads(Path(old_commands['checks'][0]['plan']).read_text())
    binding['runner_python'] = first_plan['argv'][0]
    binding['runner_files'] = {'command.py': sha(HERE / 'command.py'),
        'audit.py': sha(HERE / 'audit.py'), 'variant.py': sha(ARCHIVE / 'variant.py')}
    authorization = {'runtime_authorized': False, 'exclusive_target_window': False,
        'source_pin': binding['source_pin'], 'receipt_head': None, 'sole_rust_lease': None,
        'source_manifest_sha256': binding['source_manifest_sha256'],
        'runtime_manifest_sha256': binding['runtime_manifest_sha256'],
        'authorized_fqns': [], 'authorized_variants': [],
        'note': 'Root fills the exact FQN/variant and sole Rust window before a fresh baseline. This static file authorizes no execution.'}
    dump(out / 'binding.pre-commit.json', binding)
    dump(out / 'runtime-authorization.default.json', authorization)
    diff = ''
    for name in ['command.py', 'audit.py']:
        diff += ''.join(difflib.unified_diff((ARCHIVE / name).read_text().splitlines(True),
            (HERE / name).read_text().splitlines(True), fromfile='v1/' + name, tofile='v2/' + name))
    (out / 'controller.diff').write_text(diff)
    commands = {'automatic_queue': False, 'runtime_authorized': False, 'controller_version': 2,
        'checks': [], 'comparisons': [], 'order': old_commands['order']}
    for entry in old_commands['checks']:
        case, stage = entry['case'], entry['stage']
        case_root = out / 'runs' / case
        case_root.mkdir(parents=True, exist_ok=True)
        plan = json.loads(Path(entry['plan']).read_text())
        plan['timeoutMs'] = 2147483647
        plan['inputs'] = sorted(set(plan['inputs']) | {'.measurement55/runtime-authorization.json'})
        plan['environment'] += ' Controller v2: project timer2147483647ms; inner Popen poll900s. Timeout/interruption may send only captured fresh positive PID/start/parent-chain/unchanged-cwd TERM; no group signal or escalation. Usable results require actual command_complete with signals0.'
        plan_path = out / 'plans' / case / (stage + '.json')
        dump(plan_path, plan)
        new = dict(entry)
        new.update({'plan': str(plan_path), 'output': str(case_root / (stage + '-1'))})
        new['command'] = [*entry['command'][:3], str(plan_path), new['output']]
        new['audit'] = [binding['runner_python'], '-B', str(meta / 'audit.py'), str(out), case,
            str(Path(new['output']) / 'receipt.json'), entry['variant'], str(case_root / (stage + '.audit.json'))]
        for field in ['apply_single_point', 'restore_exact_bytes']:
            if field in new:
                new[field] = [*new[field][:3], str(out), *new[field][4:]]
        commands['checks'].append(new)
    for entry in old_commands['comparisons']:
        new = dict(entry); case, point = new['case'], new['point']
        case_root = out / 'runs' / case
        comparison = {'baseline': str(case_root / 'baseline-1/receipt.json'),
            'mutant': str(case_root / (point + '-1/receipt.json')),
            'changedInputs': ['apps/desktop/src-tauri/src/run_manager.rs'],
            'failureContains': json.loads((old / 'comparisons' / (point + '.json')).read_text())['failureContains']}
        path = out / 'comparisons' / (point + '.json'); dump(path, comparison)
        new['command'] = [*entry['command'][:3], str(path), str(case_root / (point + '.comparison.json'))]
        commands['comparisons'].append(new)
    dump(out / 'commands.json', commands)
    # Only control metadata changes. No Child/Manager/source/runtime object is modified here.
    changes = {'command.py': (HERE / 'command.py').read_bytes(), 'audit.py': (HERE / 'audit.py').read_bytes(),
        'binding.json': (out / 'binding.pre-commit.json').read_bytes(),
        'runtime-authorization.json': (out / 'runtime-authorization.default.json').read_bytes()}
    for name, raw in changes.items():
        temporary = meta / (name + '.v2-new')
        assert not temporary.exists()
        temporary.write_bytes(raw)
        os.replace(temporary, meta / name)
    unchanged(binding, source, runtime)
    for name, expected in original_archive['files'].items():
        assert sha(ARCHIVE / name) == expected['sha256'], ('old archive changed after install', name)
    dump(out / 'metadata-installation.json', {'old_bound': str(old), 'new_bound': str(out),
        'old_metadata_snapshot': str(HERE / 'previous-ignored-metadata'),
        'changed_metadata': {name: sha(meta / name) for name in changes},
        'unchanged_source_files_before_after': len(source['after']),
        'unchanged_private_runtime_files_before_after': len(runtime['files']),
        'unchanged_private_runtime_links_before_after': len(runtime['links']),
        'new_runtime_clone': False, 'product_or_fixture_changed': False, 'shared_target_accessed': False,
        'cargo_rustc_rustfmt_fixture_run': False, 'runtime_authorized': False})
    print(json.dumps({'new_bound': str(out), 'source_files_unchanged': len(source['after']),
        'runtime_files_unchanged': len(runtime['files']), 'runtime_authorized': False}))


if __name__ == '__main__':
    main()
