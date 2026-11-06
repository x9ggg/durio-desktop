import { execFileSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
const here = dirname(fileURLToPath(import.meta.url));
const target = '/Users/nineofour/.codex/worktrees/durio-p1-73-window-quit/Durio-desktop/target';
const rustProcesses = execFileSync('/bin/ps', ['-A', '-o', 'pid=,comm='], { encoding: 'utf8' }).split('\n').filter((line) => /(?:^|\/)(?:cargo|rustc|rustfmt|cargo-clippy|clippy-driver)$/.test(line.trim()));
let handles = '', status = 0, stderr = '';
try { handles = execFileSync('/usr/sbin/lsof', ['-nP', '+D', target], { encoding: 'utf8' }); }
catch (error) { status = error.status; handles = error.stdout ?? ''; stderr = error.stderr ?? ''; }
const result = { target, rustProcesses, lsofStatus: status, handles, stderr, clear: !rustProcesses.length && !handles.trim() && !stderr.trim() && status === 1 };
writeFileSync(join(here, 'rust-before-local-clean.json'), `${JSON.stringify(result, null, 2)}\n`);
console.log(JSON.stringify({ clear: result.clear, rustProcesses, target }));
if (!result.clear) process.exitCode = 1;
