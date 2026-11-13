#!/usr/bin/env python3
"""Build unsigned A from HEAD plus the reviewed, uncommitted #85 patch.

Run through scripts/agent-checks/heavy.sh. No git commit, index mutation,
signing, application launch, or source overlay is performed.
"""
import fcntl
import hashlib
import io
import json
import os
from pathlib import Path
import plistlib
import shutil
import subprocess
import tarfile
import time

REPO = Path('/Users/nineofour/Durio-desktop')
OUT = Path('/Users/nineofour/Durio-artifacts/2026-11-14/native-84-85')
EVIDENCE = REPO / '.scratch/durio-macos-v1/deliveries/native-84-85-2026-11-14/build'
PACKAGE = REPO / '.scratch/durio-macos-v1/deliveries/84-85-acceptance-2026-11-14'
SRC = OUT / 'source'
PATHS = ['Cargo.toml', 'Cargo.lock', 'pnpm-lock.yaml', 'pnpm-workspace.yaml',
         'package.json', 'tsconfig.base.json', 'apps', 'crates', 'packages', 'scripts']


def sha(path):
    with Path(path).open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def write(path, value):
    with path.open('x') as stream:
        json.dump(value, stream, ensure_ascii=False, indent=2)
        stream.write('\n')


def git(*args):
    return subprocess.check_output(['git', '-C', str(REPO), *args])


def inventory(root):
    return {str(p.relative_to(root)): sha(p) for p in sorted(root.rglob('*'))
            if p.is_file() and not p.is_symlink()}


def main():
    lock = Path(git('rev-parse', '--path-format=absolute', '--git-common-dir').decode().strip()) / 'durio-heavy.lock'
    with lock.open('rb') as stream:
        try:
            fcntl.flock(stream, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            pass
        else:
            raise RuntimeError('Run this script through heavy.sh')
    if shutil.disk_usage(REPO).free < 16 * 2**30:
        raise RuntimeError('Less than 16 GiB free for a fresh build')
    candidate = json.loads((PACKAGE / 'candidate.json').read_text())
    head = git('rev-parse', 'HEAD').decode().strip()
    assert head == candidate['baseCommit']
    patch = PACKAGE / 'candidate.patch'
    assert sha(patch) == candidate['patchSha256']
    assert patch.read_bytes() == git('diff', 'HEAD', '--', 'apps/desktop/src/RunsPanel.tsx')
    product_changes = [p for p in git('diff', '--name-only', 'HEAD').decode().splitlines() if not p.startswith('.scratch/')]
    assert product_changes == ['apps/desktop/src/RunsPanel.tsx'], product_changes
    assert not [p for p in git('ls-files', '--others', '--exclude-standard').decode().splitlines() if not p.startswith('.scratch/')]
    for item in candidate['files']:
        assert sha(REPO / item['path']) == item['sha256'], item['path']
    OUT.mkdir(parents=True, exist_ok=False)
    EVIDENCE.mkdir(parents=True, exist_ok=False)
    (EVIDENCE / 'initial-status.txt').write_bytes(git('status', '--short', '--branch'))
    (EVIDENCE / 'candidate.patch').write_bytes(patch.read_bytes())
    archive = git('archive', head, '--', *PATHS)
    SRC.mkdir()
    with tarfile.open(fileobj=io.BytesIO(archive)) as bundle:
        bundle.extractall(SRC, filter='data')
    subprocess.run(['git', 'apply', str(patch)], cwd=SRC, check=True)
    source_files = inventory(SRC)
    for relative, digest in source_files.items():
        assert sha(REPO / relative) == digest, relative
    write(EVIDENCE / 'source-binding.json', {
        'baseCommit': head, 'baseTree': git('rev-parse', 'HEAD^{tree}').decode().strip(),
        'candidate': 'baseCommit + reviewed candidate.patch; no new commit',
        'candidatePatchSha256': sha(patch), 'archiveSha256': hashlib.sha256(archive).hexdigest(),
        'source': str(SRC), 'sourceFiles': source_files, 'capturedAt': time.time_ns(),
        'buildProcedure': 'Same A commands as final-a38eaf6b; content binding replaces clean-commit guard; no N overlay',
        'checkReuse': {'path': '.scratch/checks/fu-85-pnpm-check.log', 'sha256': sha(REPO / '.scratch/checks/fu-85-pnpm-check.log')},
    })
    for relative in ['node_modules', 'apps/desktop/node_modules', 'packages/gateway/node_modules', 'apps/desktop/sidecars']:
        subprocess.run(['/bin/cp', '-cRP', str(REPO / relative), str(SRC / relative)], check=True)
    node = SRC / 'apps/desktop/sidecars/node/bin/node'
    target = SRC / 'target'
    temp = OUT / 'tmp'
    temp.mkdir()
    env = {k: os.environ[k] for k in ['HOME', 'USER', 'LOGNAME', 'LANG'] if k in os.environ}
    env.update(PATH=f'{node.parent}:{Path.home()}/.cargo/bin:/usr/bin:/bin:/usr/sbin:/sbin',
               TMPDIR=str(temp), CARGO_TARGET_DIR=str(target), CARGO_INCREMENTAL='0',
               CARGO_BUILD_JOBS='2', CARGO_NET_OFFLINE='true')

    def verify_source():
        for relative, digest in source_files.items():
            assert sha(SRC / relative) == digest, f'frozen source changed: {relative}'
            assert sha(REPO / relative) == digest, f'working source changed: {relative}'

    def run(label, argv, cwd=SRC):
        verify_source()
        folder = EVIDENCE / label
        folder.mkdir()
        args = list(map(str, argv))
        write(folder / 'plan.json', {'argv': args, 'cwd': str(cwd), 'envKeys': sorted(env), 'startedAt': time.time_ns()})
        print(f'{label}: start', flush=True)
        with (folder / 'stdout.txt').open('xb') as stdout, (folder / 'stderr.txt').open('xb') as stderr:
            proc = subprocess.run(args, cwd=cwd, env=env, stdout=stdout, stderr=stderr)
        write(folder / 'result.json', {'exitCode': proc.returncode, 'endedAt': time.time_ns(),
              'stdoutSha256': sha(folder / 'stdout.txt'), 'stderrSha256': sha(folder / 'stderr.txt')})
        verify_source()
        print(f'{label}: exit {proc.returncode}', flush=True)
        if proc.returncode:
            raise SystemExit(f'Build stopped; original failure output: {folder}')

    desktop = SRC / 'apps/desktop'
    gateway = OUT / 'gateway'
    stage = OUT / 'stage'
    supervisor = target / 'debug/durio-supervisor'
    run('01-typecheck', [node, SRC / 'node_modules/typescript/bin/tsc', '-p', desktop])
    run('02-frontend', [node, desktop / 'node_modules/vite/bin/vite.js', 'build'], desktop)
    run('03-gateway', [node, 'scripts/tier-a/gatewayBundle.ts', gateway])
    run('04-supervisor', ['cargo', 'build', '--locked', '-p', 'durio-supervisor'])
    run('05-stage', [node, 'scripts/tier-a/stage.ts', '--target', 'aarch64-apple-darwin',
                    '--gateway', gateway, '--supervisor', supervisor, '--output', stage])
    run('06-verify-stage', [node, 'scripts/tier-a/stage.ts', '--verify', stage])
    run('07-bundle-a', [node, desktop / 'node_modules/@tauri-apps/cli/tauri.js', 'build', '--debug',
                      '--bundles', 'app', '--no-sign', '--no-binary-patching', '--config', stage / 'tauri.tier-a.json'], desktop)
    frozen = OUT / 'durio.app.frozen-unsigned'
    (target / 'debug/bundle/macos/durio.app').rename(frozen)
    files = inventory(frozen)
    plist = plistlib.loads((frozen / 'Contents/Info.plist').read_bytes())
    assert plist['CFBundleIdentifier'] == 'app.durio.desktop.dev'
    assert files['Contents/MacOS/durio-supervisor'] == sha(supervisor)
    write(EVIDENCE / 'a-binding.json', {'frozen': str(frozen), 'files': files,
          'symlinks': {str(p.relative_to(frozen)): os.readlink(p) for p in frozen.rglob('*') if p.is_symlink()},
          'identifier': plist['CFBundleIdentifier'], 'noSign': True, 'noBinaryPatching': True, 'launched': False,
          'sourceBindingSha256': sha(EVIDENCE / 'source-binding.json'),
          'stageManifestSha256': sha(stage / 'resource-manifest.json'), 'supervisorSha256': sha(supervisor)})
    print(f'UNSIGNED_A_READY {frozen}', flush=True)


if __name__ == '__main__':
    os.umask(0o022)
    main()
