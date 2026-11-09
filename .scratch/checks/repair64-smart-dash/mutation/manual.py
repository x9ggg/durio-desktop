import subprocess, pathlib
p = pathlib.Path('apps/desktop/src/TerminalPanel.tsx')
orig = p.read_text()
lines = orig.split('\n')
targets = [i for i, l in enumerate(lines) if l.strip() in ('autoCapitalize="off"', 'autoCorrect="off"', 'spellCheck={false}')]
try:
    for i in targets:
        p.write_text('\n'.join(lines[:i] + lines[i+1:]))
        r = subprocess.run(['apps/desktop/sidecars/node/bin/node', '--test', 'apps/desktop/src/terminalPanel.test.ts'], capture_output=True, text=True)
        verdict = 'KILLED' if r.returncode != 0 else 'SURVIVED'
        reason = next((l.strip() for l in r.stdout.splitlines() if '未关闭' in l), '')
        print(f'{verdict}  delete line {i+1}: {lines[i].strip()}  | {reason}')
finally:
    p.write_text(orig)
