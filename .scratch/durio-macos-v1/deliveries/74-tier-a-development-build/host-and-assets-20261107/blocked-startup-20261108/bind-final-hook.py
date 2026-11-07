import hashlib
import json
import mmap
import re
import subprocess
from pathlib import Path


def git(*args):
    return subprocess.check_output(['git', *args], text=True).strip()


def sha(path):
    with Path(path).open('rb') as file:
        return hashlib.file_digest(file, 'sha256').hexdigest()


root = Path.cwd()
archive = root / '.scratch/durio-macos-v1/deliveries/74-tier-a-development-build/host-and-assets-20261107'
preflight = archive / 'combined-preflight'
blocked = archive / 'blocked-startup-20261108'
hook = blocked / 'normal-hook-2'
assert (hook / 'exit').read_text().strip() == '0'
env = dict(line.split('=', 1) for line in (hook / 'environment.txt').read_text().splitlines())
assert git('rev-parse', 'HEAD^') == env['head']
assert git('rev-parse', 'HEAD^{tree}') == env['stagedTree']
changed = [line.split('  ', 1) for line in (hook / 'changed-files-before.sha256').read_text().splitlines()]
assert set(path for _, path in changed) == set(git('diff', '--name-only', 'HEAD^', 'HEAD').splitlines())
for digest, path in changed:
    assert sha(path) == digest == hashlib.sha256(subprocess.check_output(['git', 'show', f'HEAD:{path}'])).hexdigest(), path
text = (hook / 'stderr.txt').read_text() + '\n' + (hook / 'stdout.txt').read_text()
result = next(json.loads(line) for line in text.splitlines() if line.startswith('{"status":"PASS"') and '"checks":"pnpm check"' in line)
assert result['exitCode'] == 0
rust = [tuple(map(int, count)) for count in re.findall(r'^test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;', text, re.M)]
assert rust and all(not failed for _, failed, _ in rust)
node = {}
for suite, prefix in (('desktop', 'apps/desktop test: '), ('gateway', 'packages/gateway test: '), ('scripts', '')):
    counts = {name: int(count) for name, count in re.findall(r'^' + re.escape(prefix) + r'ℹ (tests|pass|fail|skipped) (\d+)$', text, re.M)}
    assert counts['tests'] == counts['pass'] and counts['fail'] == counts['skipped'] == 0, (suite, counts)
    node[suite] = counts
compiler_logs = [preflight / 'rustc.jsonl', preflight / 'targeted-rustc.jsonl', preflight / 'targeted-2-rustc.jsonl', archive / 'normal-hook-2/rustc.jsonl', blocked / 'targeted-rustc.jsonl', blocked / 'normal-hook-1/rustc.jsonl', hook / 'rustc.jsonl']
rows = [json.loads(line) for path in compiler_logs for line in path.read_text().splitlines()]
assert all(Path(row['source']).is_relative_to(root) for row in rows)
rows = [row for row in rows if row['exitCode'] == 0]
platforms = {(path, digest): row for row in rows for path, digest in row.get('platformArtifacts', {}).items()}
target = Path(env['target'])
actual = re.findall(r"^ +Running unittests [^\n(]+\((/[^)\n]+/durio_desktop-[^/)\n]+)\)$", text, re.M)
assert len(actual) == 1, actual


def link(file, crate):
    digest = sha(file)
    hits = [(row, output) for row in rows if row['crate'] == crate for output, sha256 in row.get('binaries', {}).items() if sha256 == digest]
    if crate == 'durio_desktop':
        hits = [(row, output) for row, output in hits if Path(output) == file]
    assert hits, file
    row, output = hits[-1]
    assert sha(output) == digest, output
    linked = row['externPlatform']
    platform = platforms[(linked['path'], linked['sha256'])]
    assert sha(linked['path']) == linked['sha256']
    for path, digest_at_compile in (row['sources'] | platform['sources']).items():
        assert sha(root / path) == digest_at_compile, path
    for path in [file, linked['path']]:
        with Path(path).open('rb') as stream, mmap.mmap(stream.fileno(), 0, access=mmap.ACCESS_READ) as data:
            assert data.find(b'/private/tmp/d51q1/account-home') == -1, path
    return {'path': str(file), 'sha256': digest, 'compilerOutput': output, 'compilerSource': row['source'], 'platform': linked, 'platformSource': platform['source'], 'q1AccountMarkerAbsent': True}


all_expected = json.loads((blocked / 'targeted-plan.json').read_text())['expectedTests']
assert all(f'test {name} ... ok' in text for name in all_expected)
proof = {
    'base': env['head'], 'head': git('rev-parse', 'HEAD'), 'tree': env['stagedTree'],
    'hook': result, 'changedProductFileCount': len(changed), 'node': node,
    'rust': {'passed': sum(t[0] for t in rust), 'failed': sum(t[1] for t in rust), 'ignored': sum(t[2] for t in rust), 'perExecutable': rust},
    'focusedCasesReadBack': all_expected,
    'desktopTest': link(Path(actual[0]), 'durio_desktop'),
    'worker': link(target / 'debug/durio-supervisor', 'durio_supervisor'),
    'artifactSha256': {str(path.relative_to(archive)): sha(path) for path in compiler_logs + [hook / p for p in ('stdout.txt', 'stderr.txt', 'exit', 'environment.txt', 'changed-files-before.sha256')]},
}
with (hook / 'binding.json').open('x') as out:
    json.dump(proof, out, ensure_ascii=False, indent=2)
    out.write('\n')
print(json.dumps({key: proof[key] for key in ('head', 'tree', 'node', 'rust')}, ensure_ascii=False))
