"""One exact finite case only. The static package defaults to refusing all Rust execution.

No process enumeration, signal, retry queue, cleanup or target cache mutation is implemented here.
The project evidence runner owns its timeout behavior; timeout/signal is INVALID and never K.
"""
import hashlib
import json
import os
from pathlib import Path
import shutil
import stat
import sys

ROOT = Path(__file__).resolve().parents[1]
META = ROOT / '.measurement55'


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def verify_static(binding):
    for name in ['source', 'runtime', 'tool']:
        assert sha(META / (name + '-manifest.json')) == binding[name + '_manifest_sha256']
    assert sha(META / 'source-map.json') == binding['source_map_sha256']
    assert sha(META / 'environment.json') == binding['environment_sha256']
    for name, expected in binding['runner_files'].items():
        assert sha(META / name) == expected, ('measurement runner drift', name)
    source = json.loads((META / 'source-manifest.json').read_text())
    targets = {}
    for name, expected in source['after'].items():
        path = ROOT / name
        assert not path.is_symlink() and path.is_file()
        assert stat.S_IMODE(path.stat().st_mode) == expected['mode']
        if name in source['target_files']:
            targets[name] = sha(path)
        else:
            assert sha(path) == expected['sha256'], ('source drift', name)
    variants = [variant for variant, expected in source['variants'].items() if expected == targets]
    assert len(variants) == 1, 'source is not an exact baseline/single-point variant'
    runtime = json.loads((META / 'runtime-manifest.json').read_text())
    base = Path(runtime['root'])
    for name, expected in runtime['files'].items():
        path = base / name
        assert not path.is_symlink() and sha(path) == expected['sha256'], ('runtime drift', name)
        assert stat.S_IMODE(path.stat().st_mode) == expected['mode']
    for link in runtime['links']:
        path = base / link['path']
        assert path.is_symlink() and os.readlink(path) == link['target']
        assert str(path.resolve(strict=True)) == link['realpath']
    for name in runtime['roots']:
        path = ROOT / name
        assert path.is_symlink() and str(path.resolve(strict=True)) == str(base / name)
    short = json.loads((META / 'short-tmp-identity.json').read_text())
    path = Path(short['path']); current = path.lstat()
    assert not path.is_symlink() and path.is_dir() and str(path.resolve(strict=True)) == short['realpath'] == str(path)
    assert (current.st_dev, current.st_ino, current.st_uid, current.st_gid, stat.S_IMODE(current.st_mode)) == (
        short['device'], short['inode'], short['uid'], short['gid'], short['mode'])
    assert short['mode'] == 0o700 and short['uid'] == os.getuid()
    tools = json.loads((META / 'tool-manifest.json').read_text())
    for key in ['cargo', 'rustc', 'python3']:
        path = Path(tools[key]['invocation'])
        assert str(path.resolve(strict=True)) == tools[key]['realpath'] and sha(path.resolve(strict=True)) == tools[key]['sha256']
    return variants[0], tools


def main():
    binding = json.loads((META / 'binding.json').read_text())
    if binding.get('runtime_authorized') is not True or not binding.get('sole_rust_lease') or not binding.get('compiler_cache_preflight'):
        print('measurement55_execution_refused: static preparation is not root authorization or a sole Rust lease', flush=True)
        return 125
    argv = sys.argv[1:]
    assert len(argv) == 14
    assert argv[:7] == ['cargo', 'test', '-p', 'durio-desktop', '--bin', 'durio-desktop', '--message-format=json']
    assert argv[7] in binding['exact_fqns'].values()
    assert argv[8:] == ['--', '--exact', '--color', 'never', '--test-threads=1', '--show-output']
    assert Path.cwd().resolve() == ROOT
    variant, tools = verify_static(binding)
    if variant != 'baseline':
        source_map = json.loads((META / 'source-map.json').read_text())
        point = next(point for point in source_map['rows'] if point['id'] == variant)
        assert point['fqn'] == argv[7], 'single-point variant belongs to another exact case'
    forbidden = ['RUSTFLAGS', 'CARGO_ENCODED_RUSTFLAGS', 'RUSTDOCFLAGS', 'RUSTC_WRAPPER',
        'RUSTC_WORKSPACE_WRAPPER', 'RUSTC', 'CARGO_BUILD_TARGET', 'NODE_OPTIONS', 'DURIO_TEST_SUPERVISOR']
    assert not any(os.environ.get(name) for name in forbidden), 'unbound compiler/runtime injection'
    assert not any(name.startswith('DYLD_') and value for name, value in os.environ.items())
    assert shutil.disk_usage(ROOT).free >= 4 * 1024**3, 'less than 4GiB before this new build; resource gate, not user approval'
    env = dict(os.environ)
    env.update(json.loads((META / 'environment.json').read_text()))
    env.pop('NODE_TEST_CONTEXT', None)
    print(json.dumps({'measurement55': 'exact_execution', 'fqn': argv[7], 'variant': variant,
        'source_pin': binding['source_pin'], 'sole_rust_lease': binding['sole_rust_lease'],
        'cache_preflight': binding['compiler_cache_preflight']}), flush=True)
    os.execvpe(tools['cargo']['invocation'], [tools['cargo']['invocation'], *argv[1:]], env)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (AssertionError, OSError, ValueError, KeyError) as error:
        print('measurement55_fixture_invalid: ' + str(error), flush=True)
        sys.exit(125)
