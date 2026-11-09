import subprocess, pathlib
SRC = pathlib.Path('apps/desktop/src')
TEST = ['apps/desktop/sidecars/node/bin/node', '--test', 'apps/desktop/src/literalInput.test.ts']
mutants = []
lit = SRC / 'literalInput.ts'
for old, new in [("spellCheck: false", "spellCheck: true"), ("autoCorrect: 'off'", "autoCorrect: 'on'"), ("autoCapitalize: 'off'", "autoCapitalize: 'on'")]:
    mutants.append((lit, f'{old} -> {new}', lambda s, o=old, n=new: s.replace(o, n)))
for name in ['FilesPanel.tsx', 'TerminalPanel.tsx', 'EditorPanel.tsx', 'VerificationPanel.tsx']:
    p = SRC / name
    lines = p.read_text().split('\n')
    for i, l in enumerate(lines):
        if l.strip() in ('{...LITERAL}', "import { LITERAL } from './literalInput.ts';"):
            mutants.append((p, f'delete line {i+1}: {l.strip()}', lambda s, i=i: '\n'.join(s.split('\n')[:i] + s.split('\n')[i+1:])))
for p, desc, f in mutants:
    orig = p.read_text()
    try:
        p.write_text(f(orig))
        assert p.read_text() != orig
        r = subprocess.run(TEST, capture_output=True, text=True)
        diag = next((l.strip() for l in r.stdout.splitlines() if '未关闭' in l or '不是共享' in l or 'spellCheck' in l or 'autoC' in l), '')
        print(f"{'KILLED' if r.returncode else 'SURVIVED'}  {p.name} {desc}  | {diag}")
    finally:
        p.write_text(orig)
