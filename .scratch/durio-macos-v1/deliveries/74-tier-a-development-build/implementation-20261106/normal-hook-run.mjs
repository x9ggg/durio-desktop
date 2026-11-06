// Run only after the coordinator grants the exclusive Rust window.
import { readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
const here=dirname(fileURLToPath(import.meta.url));
const root=resolve(here,'../../../../..');
process.chdir(root);
process.env.PATH=`${join(root,'apps/desktop/sidecars/node/bin')}:${process.env.PATH}`;
process.env.CARGO_TARGET_DIR='/Users/nineofour/.codex/worktrees/durio-p1-73-window-quit/Durio-desktop/target';
process.env.CARGO_INCREMENTAL='0';
process.env.CARGO_BUILD_JOBS='2';
process.env.RUST_TEST_THREADS='4';
const {runEvidence}=await import(pathToFileURL(join(root,'scripts/agent-checks/evidence.mjs')).href);
const plan=JSON.parse(readFileSync(join(here,'plans/normal-hook.json'),'utf8'));
const result=await runEvidence(plan,{root,out:join(here,'checks/normal-hook')});
console.log(JSON.stringify({verdict:result.verdict,out:join(here,'checks/normal-hook')}));
if(result.verdict!=='PASS')process.exitCode=1;
