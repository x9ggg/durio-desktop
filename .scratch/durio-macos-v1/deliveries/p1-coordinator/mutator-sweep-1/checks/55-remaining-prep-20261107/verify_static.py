"""Static source/runtime/plan checks and the explicit execution refusal; no Rust/tool fixture."""
import ast
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import stat
import subprocess
import sys

from tree_sitter_language_pack import get_parser


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    bound, report = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
    assert not report.exists()
    binding = json.loads((bound / 'binding.pre-commit.json').read_text())
    worker = Path(binding['worker']); meta = worker / '.measurement55'
    actual_binding = json.loads((meta / 'binding.json').read_text())
    assert actual_binding['runtime_authorized'] is False
    assert actual_binding['sole_rust_lease'] is None and actual_binding['compiler_cache_preflight'] is None
    source = json.loads((bound / 'source-manifest.json').read_text())
    rust = get_parser('rust')
    parsed = []
    for name, expected in source['after'].items():
        path = worker / name
        assert not path.is_symlink() and sha(path) == expected['sha256']
        assert stat.S_IMODE(path.stat().st_mode) == expected['mode']
        if name in source['changed_files'] and name.endswith('.rs'):
            assert not rust.parse(path.read_bytes()).root_node.has_error, name
            parsed.append(name)
    for path in bound.parent.glob('*.py'):
        ast.parse(path.read_text(), filename=str(path))
    spec = importlib.util.spec_from_file_location('measurement55_command', meta / 'command.py')
    command = importlib.util.module_from_spec(spec); spec.loader.exec_module(command)
    assert command.verify_static(actual_binding)[0] == 'baseline'
    rows = json.loads((bound / 'source-map.json').read_text())['rows']
    roundtrips = []
    for row in rows:
        raw = (worker / row['file']).read_bytes()
        start, end = row['byte_start'], row['byte_end']
        assert raw[start:end] == row['original'].encode() and sha(worker / row['file']) == row['file_sha256']
        mutant = raw[:start] + row['replacement'].encode() + raw[end:]
        assert hashlib.sha256(mutant).hexdigest() == row['mutant_file_sha256']
        assert not rust.parse(mutant).root_node.has_error
        restored = mutant[:start] + row['original'].encode() + mutant[start + len(row['replacement'].encode()):]
        assert restored == raw
        assert sha(bound / 'mutants' / (row['id'] + '.diff')) == row['patch_sha256']
        roundtrips.append({'point': row['id'], 'in_memory_byte_roundtrip': True, 'syntax_only': True, 'fixture_or_compiler_run': False})
    commands = json.loads((bound / 'commands.json').read_text())
    assert commands['automatic_queue'] is False and commands['runtime_authorized'] is False
    assert len(commands['checks']) == 6
    for item in commands['checks']:
        plan = json.loads(Path(item['plan']).read_text())
        assert len(plan['expectedTests']) == 1 and plan['parser'] == 'cargo'
        assert plan['argv'][10] == plan['expectedTests'][0]
        assert item['case'] in ['approved-run', 'missing-node']
        assert not Path(item['output']).exists() and Path(item['output']).parent.is_dir()
    rejected = subprocess.run([sys.executable, '-B', str(meta / 'command.py')], cwd=worker, capture_output=True, text=True)
    assert rejected.returncode == 125 and 'measurement55_execution_refused:' in rejected.stdout
    result = {'state': 'STATIC_CHECKS_PASS_NOT_RUNTIME_EVIDENCE', 'source_pin': binding['source_pin'],
        'bound': str(bound), 'source_files': len(source['after']), 'syntax_parsed_changed_rust': parsed,
        'single_point_roundtrips': roundtrips, 'exact_case_plans': 6, 'execution_refusal_exit': rejected.returncode,
        'execution_refusal_stdout': rejected.stdout, 'rust_typechecked': False, 'cargo_rustc_rustfmt_fixture_run': False,
        'shared_target_accessed': False, 'runtime_authorized': False}
    report.write_text(json.dumps(result, indent=2, ensure_ascii=False) + '\n')
    print(json.dumps({'state': result['state'], 'report': str(report), 'runtime_authorized': False}))


if __name__ == '__main__':
    main()
