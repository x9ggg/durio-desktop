#!/usr/bin/env python3
"""Sign only frozen A with the previously verified signing recipe; do not launch."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent
ROOT = Path('/Users/nineofour/Durio-artifacts/2026-11-14/native-84-85')
APP = ROOT / 'signed/a/durio.app'
OUT = HERE / 'signing'
BINDING = HERE / 'build/a-binding.json'


def sha(path):
    with Path(path).open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def record(label, args):
    proc = subprocess.run(list(map(str, args)), capture_output=True, text=True)
    result = {'argv': list(map(str, args)), 'exitCode': proc.returncode,
              'stdout': proc.stdout, 'stderr': proc.stderr, 'at': time.time_ns()}
    with (OUT / f'{label}.json').open('x') as stream:
        json.dump(result, stream, ensure_ascii=False, indent=2)
    return result


def main():
    OUT.mkdir(exist_ok=False)
    procedure = json.loads((HERE / 'signing-procedure.json').read_text())
    for name, digest in procedure['unchangedScripts'].items():
        assert sha(HERE / name) == digest
    binding = json.loads(BINDING.read_text())
    frozen = Path(binding['frozen'])
    assert record('verify-frozen', [sys.executable, '-B', HERE / 'verify_tree.py', frozen, BINDING])['exitCode'] == 0
    APP.parent.mkdir(parents=True, exist_ok=False)
    subprocess.run(['/bin/cp', '-cRP', frozen, APP], check=True)
    assert record('verify-clone', [sys.executable, '-B', HERE / 'verify_tree.py', APP, BINDING])['exitCode'] == 0
    ent = ROOT / 'source/apps/desktop/src-tauri/entitlements'
    for name, digest in procedure['entitlements'].items():
        assert sha(ent / name) == digest
    result = record('sign', ['/bin/sh', HERE / 'sign.sh', APP, ent, OUT])
    if result['exitCode']:
        raise SystemExit(f'Signing failed; original output: {OUT / "sign.log"}')
    result = record('record-command', [sys.executable, '-B', HERE / 'record.py', APP, BINDING, OUT / 'record.json'])
    assert result['exitCode'] == 0
    finish(procedure)


def finish(procedure):
    assert json.loads((OUT / 'sign.json').read_text())['exitCode'] == 0
    report = json.loads((OUT / 'record.json').read_text())
    assert report['hashMap']['explained']
    assert report['verifyDeepStrict']['exit'] == 0
    for info in report['objects'].values():
        assert info['verifyStrict']['exit'] == 0
        assert info['teamIdentifier'] == procedure['expectedTeam']
    for info in report['preservedCodex'].values():
        assert info['verifyStrict']['exit'] == 0
        assert info['teamIdentifier'] == '2DC432GLL2'
    outer = report['objects']['.app']
    assert outer['identifier'] == procedure['expectedIdentifier']
    previous = json.loads((HERE.parent / 'final-a38eaf6b-2026-11-10/signed-a/record.json').read_text())
    requirement = previous['objects']['.app']['designatedRequirement']
    assert outer['designatedRequirement'] == requirement
    assert record('cross-dr-literal', ['codesign', '--verify', '--strict', '-R', '=' + requirement, APP])['exitCode'] == 0
    record('spctl-observation', ['spctl', '--assess', '--type', 'execute', '--verbose=4', APP])
    files = {str(p.relative_to(APP)): sha(p) for p in sorted(APP.rglob('*')) if p.is_file() and not p.is_symlink()}
    manifest = OUT / 'bundle-sha256.txt'
    with manifest.open('x') as stream:
        for name, digest in files.items():
            stream.write(f'{digest}  {name}\n')
    ready = {'app': str(APP), 'cdhash': outer['cdhash'], 'identifier': outer['identifier'],
             'team': outer['teamIdentifier'], 'authority': outer['authority'],
             'bundleManifestSha256': sha(manifest), 'files': len(files),
             'sourceBindingSha256': sha(HERE / 'build/source-binding.json'),
             'unsignedBindingSha256': sha(BINDING), 'recordSha256': sha(OUT / 'record.json'),
             'deepStrictExit': 0, 'priorDesignatedRequirementMatches': True, 'launched': False,
             'signedAt': time.time_ns()}
    with (OUT / 'READY.json').open('x') as stream:
        json.dump(ready, stream, ensure_ascii=False, indent=2)
    print(json.dumps(ready, ensure_ascii=False))


if __name__ == '__main__':
    os.umask(0o022)
    if sys.argv[1:] == ['--finish-recording']:
        finish(json.loads((HERE / 'signing-procedure.json').read_text()))
    else:
        assert len(sys.argv) == 1
        main()
