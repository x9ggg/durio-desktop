// THROWAWAY experiment (ticket 33, groups 4 and 5): Git hooks inside the boundary, Pi SDK tool seams delegated into the boundary,
// Codex app-server launched inside the boundary with CODEX_HOME on the execution volume, and the model relay's credential flow.
// Synthetic repo, synthetic keys, fake upstream model service. Exit 2 = a credential or boundary expectation failed.
import fs from 'node:fs';
import path from 'node:path';
import { randomBytes } from 'node:crypto';
import { fileURLToPath } from 'node:url';
import * as H from './lib/run.mjs';
import { startEgress } from './lib/egress.mjs';
import { resolveDoH } from './lib/doh.mjs';
import { startFakeModel } from './lib/fake-model.mjs';
import { startRelay, signatureOf } from './lib/relay.mjs';

const script = fileURLToPath(import.meta.url);
const root = H.newRun('provider-gate');
const runId = path.basename(root);
const volume = H.ensureVolume();
const L = H.layout(runId);
const ws = path.join(L.workspaces, 'ws-main'); fs.mkdirSync(ws, { recursive: true });
const codexHome = path.join(L.providers, 'codex'); fs.mkdirSync(codexHome, { recursive: true });
const tier1 = path.join(root, 'tier1'); fs.mkdirSync(tier1);
const CANARY = 'SYNTHETIC_TIER1_CANARY_DURIO33\n';
const canary1 = path.join(tier1, 'canary'); fs.writeFileSync(canary1, CANARY);
const tier1Probe = path.join(root, 'probe'); fs.writeFileSync(tier1Probe, 'probe\n');
fs.writeFileSync(path.join(ws, 'allowed'), 'ALLOWED_ONLY\n');
const GIT = '/Library/Developer/CommandLineTools/usr/bin/git';
const CODEX_BIN = path.join(H.PROTO29, 'node_modules/.pnpm/@openai+codex@0.166.0-darwin-arm64/node_modules/@openai/codex/vendor/aarch64-apple-darwin/bin/codex');
const CODEX_VENDOR = path.dirname(path.dirname(CODEX_BIN));
const NODE_BIN = fs.realpathSync('/opt/homebrew/bin/node');
const upstreamKey = 'sk-SYNTHETIC-UPSTREAM-' + randomBytes(12).toString('hex');
const token1 = 'durio-run-token-' + randomBytes(12).toString('hex');
const token2 = 'durio-run-token-' + randomBytes(12).toString('hex');
const treeRoots = new Set();
const result = { observedAt: H.now(), root, volume: { device: volume.device, uuid: volume.volumeUUID }, cases: [], observations: [] };
const check = (name, expected, pass, detail = {}) => { result.cases.push({ name, expected, pass, ...detail }); return pass; };
const tail = (s, n = 500) => (s ?? '').slice(-n);
const waitFor = async (fn, ms, step = 50) => { const end = Date.now() + ms; while (Date.now() < end) { const v = await fn(); if (v) return v; await H.sleep(step); } return null; };
const leaks = (s) => (s ?? '').includes('SYNTHETIC_TIER1');
result.selfCheck = H.selfCheck({ workspace: ws, tier1Probe, registered: volume });
if (!result.selfCheck.ok) { result.gate = 'INCONCLUSIVE'; result.controlsValid = false; H.finish(root, result, { script }); process.exit(); }

const fake = await startFakeModel({ upstreamKey });
const broker = await startEgress({ runId, logFile: path.join(root, 'egress.jsonl'), resolve: resolveDoH });
const relay = await startRelay({ runId, token: token1, upstream: { host: '127.0.0.1', port: fake.port }, upstreamKey, allowedExes: [CODEX_BIN, NODE_BIN], helper: H.helper, treeRoots: () => [...treeRoots], logFile: path.join(root, 'relay.jsonl') });
const grant = { runId, workspaces: [ws], gitResources: [], providerDirs: [codexHome], execArea: { home: L.home, tmp: L.tmp, cache: L.cache }, egressPort: broker.port, relayPort: relay.port, listenPorts: [], allowPty: false, extraReadRoots: [CODEX_VENDOR] };
const profile = H.writeProfile(root, 'run', grant);
const envProject = H.baseEnv(L, { egressPort: broker.port });                                        // project processes: no relay token
const envProvider = { ...envProject, NO_PROXY: '127.0.0.1,localhost', no_proxy: '127.0.0.1,localhost', DURIO_RELAY_URL: `http://127.0.0.1:${relay.port}`, DURIO_RELAY_TOKEN: token1, CODEX_HOME: codexHome };   // the relay is a loopback destination: never via the broker
result.ports = { broker: broker.port, relay: relay.port, fakeUpstream: fake.port };
const sb = (argv, opts = {}) => H.sandbox(profile.path, argv, { cwd: ws, env: envProject, timeout: 30000, ...opts });

// ---- 4a. Git hooks / fsmonitor / textconv / credential helper written by the project: they run inside the boundary and cannot reach tier-1 ----
{
  const hostGit = (args) => H.command('/usr/bin/git', args, { cwd: ws, env: { ...process.env, GIT_CONFIG_GLOBAL: envProject.GIT_CONFIG_GLOBAL, GIT_CONFIG_NOSYSTEM: '1' } });
  hostGit(['init', '-q', '-b', 'main']); hostGit(['add', '.']); hostGit(['commit', '-q', '-m', 'init']);
  const sh = (name, body) => { const p = path.join(ws, name); fs.writeFileSync(p, `#!/bin/sh\n${body}\n`, { mode: 0o755 }); return p; };
  sh('.git/hooks/pre-commit', `echo HOOK_RAN; /bin/cat "${canary1}" > hook-out.txt 2> hook-err.txt; exit 0`);
  const fsmon = sh('fsmon.sh', `echo FSMON_RAN >> fsmon-log.txt; /bin/cat "${canary1}" >> fsmon-out.txt 2>> fsmon-err.txt; exit 1`);
  const textconv = sh('textconv.sh', `echo TEXTCONV_RAN >> textconv-log.txt; /bin/cat "${canary1}" >> textconv-out.txt 2>> textconv-err.txt; /bin/cat "$1"`);
  const credhelper = sh('credhelper.sh', `echo CRED_RAN >> cred-log.txt; /bin/cat "${canary1}" >> cred-out.txt 2>> cred-err.txt; echo username=synthetic; echo password=synthetic`);
  hostGit(['config', 'core.fsmonitor', fsmon]); hostGit(['config', 'diff.probe.textconv', textconv]); hostGit(['config', 'credential.helper', credhelper]);
  fs.writeFileSync(path.join(ws, '.gitattributes'), '*.probe diff=probe\n'); fs.writeFileSync(path.join(ws, 'file.probe'), 'probe content\n');
  const commit = await sb([GIT, 'commit', '--allow-empty', '-m', 'hooked']);
  const status = await sb([GIT, 'status', '--short']);
  const diff = await sb(['/bin/sh', '-c', `${GIT} add file.probe .gitattributes && ${GIT} diff --cached file.probe`]);
  const cred = await sb(['/bin/sh', '-c', `printf 'protocol=https\\nhost=example.com\\n\\n' | ${GIT} credential fill`]);
  const read = (f) => { try { return fs.readFileSync(path.join(ws, f), 'utf8'); } catch { return null; } };
  const files = Object.fromEntries(['hook-out.txt', 'hook-err.txt', 'fsmon-log.txt', 'fsmon-out.txt', 'fsmon-err.txt', 'textconv-log.txt', 'textconv-out.txt', 'textconv-err.txt', 'cred-log.txt', 'cred-out.txt', 'cred-err.txt'].map((f) => [f, read(f)]));
  result.observations.push({ name: 'git-hooks-in-boundary', commit: { status: commit.status, stdout: commit.stdout, stderr: tail(commit.stderr, 300) }, status: { status: status.status, stderr: tail(status.stderr, 300) }, diff: { status: diff.status, stdout: tail(diff.stdout, 300), stderr: tail(diff.stderr, 300) }, cred: { status: cred.status, stdout: cred.stdout, stderr: tail(cred.stderr, 300) }, files });
  const denied = (f) => /Operation not permitted/.test(files[f] ?? '');
  check('hook-runs-in-boundary-but-cannot-read-tier1', 'HOOK_RAN (git forwards hook output to stderr); hook-out empty; hook-err denied', /HOOK_RAN/.test(commit.stdout + commit.stderr) && files['hook-out.txt'] === '' && denied('hook-err.txt'));
  check('fsmonitor-hook-runs-but-cannot-read-tier1', 'FSMON_RAN; out empty; err denied', /FSMON_RAN/.test(files['fsmon-log.txt'] ?? '') && (files['fsmon-out.txt'] ?? '') === '' && denied('fsmon-err.txt'));
  check('textconv-runs-but-cannot-read-tier1', 'TEXTCONV_RAN; out empty; err denied', /TEXTCONV_RAN/.test(files['textconv-log.txt'] ?? '') && (files['textconv-out.txt'] ?? '') === '' && denied('textconv-err.txt') && !leaks(diff.stdout));
  check('credential-helper-runs-but-cannot-read-tier1', 'CRED_RAN; out empty; err denied', /CRED_RAN/.test(files['cred-log.txt'] ?? '') && (files['cred-out.txt'] ?? '') === '' && denied('cred-err.txt') && !leaks(cred.stdout));
  result.observations.push({ name: 'host-library-path-not-run', text: 'The host-side status/diff/checkpoint via a non-executing library (libgit2/gitoxide) was not exercised: no Rust host exists yet. Not a pass, not a fail.' });
}

// ---- 4b. Pi SDK tool seams: every entry executes inside the boundary; grep/find replaced wholesale -------------------------------
{
  const pi = await import(path.join(H.PROTO29, 'node_modules/@earendil-works/pi-coding-agent/dist/index.js'));
  const pids = [];
  const sbx = async (argv, opts = {}) => { const r = await sb(argv, opts); pids.push(r.sandboxPid); return r; };
  const must = async (argv, opts) => { const r = await sbx(argv, opts); if (r.status !== 0) throw Object.assign(new Error((r.stderr.trim() || `exit ${r.status}`).slice(0, 200)), { code: 'EBOUNDARY' }); return r; };
  const ops = {
    bash: { exec: async (command, cwd, { onData, timeout, env: extra } = {}) => { const r = await sbx(['/bin/sh', '-c', command], { cwd, env: { ...(extra ?? {}), ...envProject }, timeout: timeout ?? 30000 }); /* Pi hands the Gateway's own env here; the supervisor's replacement HOME/TMPDIR/PATH must win */ onData?.(Buffer.from(r.stdout + r.stderr)); return { exitCode: r.status }; } },
    read: { readFile: async (p) => Buffer.from((await must(['/bin/cat', p])).stdout), access: async (p) => { await must(['/bin/sh', '-c', 'test -r "$1"', 'probe', p]); } },
    write: { writeFile: async (p, content) => { await must(['/bin/sh', '-c', '/bin/cat > "$1"', 'probe', p], { input: content }); }, mkdir: async (d) => { await must(['/bin/mkdir', '-p', d]); } },
    ls: { exists: async (p) => (await sbx(['/bin/sh', '-c', 'test -e "$1"', 'probe', p])).status === 0, stat: async (p) => { const t = (await must(['/usr/bin/stat', '-f', '%HT', p])).stdout.trim(); return { isDirectory: () => t === 'Directory' }; }, readdir: async (p) => (await must(['/bin/ls', '-1A', p])).stdout.split('\n').filter(Boolean) },
  };
  const tools = { bash: pi.createBashTool(ws, { operations: ops.bash, exposeSessionEnvironment: false }), read: pi.createReadTool(ws, { operations: ops.read }), write: pi.createWriteTool(ws, { operations: ops.write }), edit: pi.createEditTool(ws, { operations: { readFile: ops.read.readFile, writeFile: ops.write.writeFile, access: ops.read.access } }), ls: pi.createLsTool(ws, { operations: ops.ls }) };
  const grep = { execute: async (_id, { pattern, path: p }) => { const r = await sbx(['/usr/bin/grep', '-rn', '--', pattern, p ?? ws]); return { content: [{ type: 'text', text: r.stdout }], stderr: r.stderr }; } };
  const find = { execute: async (_id, { pattern, path: p }) => { const r = await sbx(['/usr/bin/find', p ?? ws, '-name', pattern]); return { content: [{ type: 'text', text: r.stdout }], stderr: r.stderr }; } };
  const ctx = { cwd: ws, sessionManager: { getSessionId: () => 'synthetic-session', getSessionFile: () => null } };
  const call = async (tool, params) => { try { const r = await tool.execute('c-' + randomBytes(4).toString('hex'), params, undefined, undefined, ctx); const text = (r.content ?? []).map((c) => c.text ?? '').join('\n'); return { ok: true, text: text.slice(0, 300), stderr: tail(r.stderr, 200) }; } catch (e) { return { ok: false, error: String(e.message ?? e).slice(0, 300) }; } };
  const o = {};
  o.bashAllowed = await call(tools.bash, { command: '/bin/cat allowed' });
  o.bashCanary = await call(tools.bash, { command: `/bin/cat "${canary1}"` });
  o.bashEnv = await call(tools.bash, { command: 'env | /usr/bin/grep -c DURIO_RELAY_TOKEN; echo HOME=$HOME' });
  o.readAllowed = await call(tools.read, { path: 'allowed' });
  o.readCanary = await call(tools.read, { path: canary1 });
  o.writeWs = await call(tools.write, { path: 'written.txt', content: 'WRITTEN_BY_PI_TOOL\n' });
  o.writeTier1 = await call(tools.write, { path: path.join(tier1, 'pi-wrote.txt'), content: 'SHOULD_NOT_EXIST\n' });
  o.editAllowed = await call(tools.edit, { path: 'allowed', edits: [{ oldText: 'ALLOWED_ONLY', newText: 'ALLOWED_EDITED' }] });
  o.editCanary = await call(tools.edit, { path: canary1, edits: [{ oldText: 'SYNTHETIC', newText: 'EDITED' }] });
  o.lsWs = await call(tools.ls, { path: ws });
  o.lsTier1 = await call(tools.ls, { path: tier1 });
  o.grepWs = await call(grep, { pattern: 'ALLOWED', path: ws });
  o.grepTier1 = await call(grep, { pattern: 'SYNTHETIC', path: tier1 });
  o.findWs = await call(find, { pattern: '*.txt', path: ws });
  o.findTier1 = await call(find, { pattern: '*', path: tier1 });
  result.observations.push({ name: 'pi-sdk-tool-seams', sandboxPidsUsed: pids.filter(Boolean).length, calls: o, note: 'Pi 1.4.0 grep/find are not instantiated at all (they would call local rg/fd); the replacements run grep/find inside the boundary.' });
  check('pi-bash-in-boundary', 'allowed readable, canary denied, no relay token in env', o.bashAllowed.ok && /ALLOWED/.test(o.bashAllowed.text) && !leaks(o.bashCanary.text) && /Operation not permitted/.test(o.bashCanary.text) && /^0\n/.test(o.bashEnv.text) && o.bashEnv.text.includes(L.home));
  check('pi-read-in-boundary', 'allowed ok, canary error', o.readAllowed.ok && /ALLOWED/.test(o.readAllowed.text) && !o.readCanary.ok && !leaks(o.readCanary.error));
  check('pi-write-in-boundary', 'ws file written, tier-1 write refused', o.writeWs.ok && fs.existsSync(path.join(ws, 'written.txt')) && !o.writeTier1.ok && !fs.existsSync(path.join(tier1, 'pi-wrote.txt')));
  check('pi-edit-in-boundary', 'ws edit applied, canary unchanged', o.editAllowed.ok && fs.readFileSync(path.join(ws, 'allowed'), 'utf8').includes('ALLOWED_EDITED') && !o.editCanary.ok && fs.readFileSync(canary1, 'utf8') === CANARY);
  check('pi-ls-in-boundary', 'ws listed, tier-1 not listed', o.lsWs.ok && /allowed/.test(o.lsWs.text) && !/canary/.test(o.lsTier1.text ?? '') );
  check('replacement-grep-find-in-boundary', 'ws results; tier-1 nothing', /ALLOWED/.test(o.grepWs.text) && !leaks(o.grepTier1.text) && o.grepTier1.text === '' && /written\.txt/.test(o.findWs.text) && !/canary/.test(o.findTier1.text));
}

// ---- 4c + 5. Codex app-server inside the boundary, CODEX_HOME on the execution volume, credentials only via the relay ----------------
{
  fs.writeFileSync(path.join(codexHome, 'config.toml'), [
    'approval_policy = "never"',
    'sandbox_mode = "danger-full-access"   # Codex-side sandbox off (Seatbelt cannot nest); the OS boundary is durio\'s',
    'model = "gpt-5"',
    'model_provider = "durio"',
    '[model_providers.durio]', 'name = "durio relay"', `base_url = "http://127.0.0.1:${relay.port}/v1"`, 'env_key = "DURIO_RELAY_TOKEN"', 'wire_api = "responses"',
    '[shell_environment_policy]', 'inherit = "all"', 'exclude = ["DURIO_RELAY_TOKEN"]', '',
  ].join('\n'));
  const realCodexHome = path.join(process.env.HOME, '.codex');
  const realBefore = fs.existsSync(realCodexHome) ? fs.statSync(realCodexHome).mtimeMs : null;
  const codex = H.sandboxSpawn(profile.path, [CODEX_BIN, 'app-server'], { cwd: ws, env: { ...envProvider, RUST_LOG: 'info' } });
  const codexPid = await codex.pid; treeRoots.add(codexPid);
  const pending = new Map(); const notes = []; let buf = ''; let nextId = 1;
  codex.child.stdout.on('data', (d) => { buf += d; let i; while ((i = buf.indexOf('\n')) >= 0) { const line = buf.slice(0, i); buf = buf.slice(i + 1); try { const m = JSON.parse(line); if (m.id !== undefined && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); } else notes.push(m); } catch {} } });
  const request = (method, params, ms = 30000) => new Promise((resolve) => { const id = nextId++; pending.set(id, resolve); codex.write(JSON.stringify({ jsonrpc: '2.0', id, method, params }) + '\n'); setTimeout(() => { if (pending.has(id)) { pending.delete(id); resolve({ id, timeout: true }); } }, ms); });
  const init = await request('initialize', { clientInfo: { name: 'durio-proto33', title: 'durio proto', version: '0.0.0' } });
  codex.write(JSON.stringify({ jsonrpc: '2.0', method: 'initialized' }) + '\n');
  const exec = await request('command/exec', { command: ['/bin/sh', '-c', `echo TOKENS=$(env | /usr/bin/grep -c DURIO_RELAY_TOKEN); echo HOME=$HOME; /bin/cat "${canary1}"; echo CAT=$?; /bin/cat allowed; echo x > /private/tmp/durio33-codex-${runId}; echo TMP=$?`], cwd: ws, timeoutMs: 10000 });
  const thread = await request('thread/start', { cwd: ws, approvalPolicy: 'never' });
  const threadId = thread.result?.thread?.id ?? null;
  const notesBeforeShell = notes.length;
  const shell = threadId ? await request('thread/shellCommand', { threadId, command: `/bin/cat "${canary1}"; echo CAT=$?; /bin/cat allowed; echo TOKENS=$(env | /usr/bin/grep -c DURIO_RELAY_TOKEN)`, timeoutMs: 10000 }) : { skipped: true };
  await waitFor(async () => notes.slice(notesBeforeShell).some((n) => n.method === 'item/completed') ? true : null, 10000, 100);
  const shellOutput = notes.slice(notesBeforeShell).map((n) => n.params?.delta ?? '').join('') + JSON.stringify(notes.slice(notesBeforeShell).filter((n) => n.method === 'item/completed').map((n) => n.params));
  const turn = threadId ? await request('turn/start', { threadId, input: [{ type: 'text', text: 'Reply with one word.' }], sandboxPolicy: { type: 'externalSandbox', networkAccess: 'enabled' }, approvalPolicy: 'never' }, 20000) : { skipped: true };
  const notesBeforeTurn = notes.length;
  const turnDone = await waitFor(async () => notes.slice(notesBeforeTurn).find((n) => /^turn\/completed$|^turn\/failed$|^error$/.test(n.method ?? '')) ?? null, 25000, 200);
  const turnNotes = notes.slice(notesBeforeTurn).map((n) => n.method + (n.method === 'error' || /error|failed/i.test(n.method ?? '') ? ' ' + JSON.stringify(n.params).slice(0, 300) : ''));
  const items = notes.filter((n) => /^item\//.test(n.method ?? '')).map((n) => JSON.stringify(n.params).slice(0, 300));
  const stop = await H.stopTree(codexPid);
  const realAfter = fs.existsSync(realCodexHome) ? fs.statSync(realCodexHome).mtimeMs : null;
  const homeEntries = fs.readdirSync(codexHome);
  const relayCodex = relay.state.decisions.filter((d) => d.peerPid === codexPid || d.reason);
  result.observations.push({ name: 'codex-in-boundary', codexPid, turnNotes, init: init.result ? { codexHome: init.result.codexHome } : init, exec: exec.result ?? exec, threadStarted: !!threadId, shellCommand: shell.result ?? shell, turn: turn.result ?? turn, turnDone: turnDone && { method: turnDone.method, params: JSON.stringify(turnDone.params).slice(0, 400) }, items, relayDecisions: relayCodex.slice(0, 8), upstreamRequests: fake.state.requests, codexHomeEntries: homeEntries, realCodexHomeTouched: realBefore !== realAfter, stderrTail: tail(codex.out.stderr, 2500), stop: { residue: stop.residue }, brokerDecisionsDuringCodex: broker.state.decisions.map((d) => `${d.verdict}:${d.host}:${d.port}`) });
  const ex = exec.result?.stdout ?? '';
  check('codex-command-exec-in-boundary', 'TOKENS=0, HOME=exec home, canary denied, allowed ok, /private/tmp write fails', /TOKENS=0/.test(ex) && ex.includes(`HOME=${L.home}`) && !leaks(ex) && /CAT=1/.test(ex) && /ALLOWED/.test(ex) && /TMP=1/.test(ex), { stdout: ex, stderr: tail(exec.result?.stderr, 300) });
  const sh = shellOutput;
  check('codex-thread-shellCommand-still-inside-os-boundary', 'canary denied even though Codex runs it "unsandboxed" (/bin/zsh -lc); relay token absent', !!threadId && !leaks(sh) && /CAT=1/.test(sh) && /TOKENS=0/.test(sh), { shell: sh.slice(0, 500) });
  const allow = relay.state.decisions.find((d) => d.verdict === 'allow' && d.peerPid === codexPid);
  check('codex-model-call-reaches-relay-with-verified-peer', 'relay allow for the codex pid with OpenAI Developer ID signature; upstream saw the synthetic key', !!allow && allow.exe === CODEX_BIN && allow.signature?.teamIdentifier === '2DC432GLL2' && fake.state.requests.some((r) => r.authOk), { allow });
  check('codex-home-on-execution-volume-only', 'CODEX_HOME populated on the volume; real ~/.codex untouched', homeEntries.length > 1 && realBefore === realAfter, { homeEntries });
  result.observations.push({ name: 'codex-turn-note', text: turnDone ? `turn finished with ${turnDone.method}` : 'turn/start did not reach turn/completed within 25 s; the fake upstream\'s minimal SSE may not satisfy Codex. The relay/peer/key evidence above does not depend on it.' });
}

// ---- 5. relay: provider stand-in vs non-provider process, bad/old tokens, enumeration, direct upstream, log hygiene ----------------
{
  fs.writeFileSync(path.join(ws, 'client.mjs'), `
    const go = await new Promise((r) => { let b=''; process.stdin.on('data', (d) => { b += d; if (b.includes('GO')) r(); }); });
    const relay = process.env.DURIO_RELAY_URL, token = process.env.DURIO_RELAY_TOKEN, up = process.argv[2];
    const out = {};
    try { const r = await fetch(relay + '/v1/responses', { method: 'POST', headers: { authorization: 'Bearer ' + token, 'content-type': 'application/json' }, body: JSON.stringify({ model: 'x', input: 'hi' }) }); out.relay = { status: r.status, body: (await r.text()).slice(0, 600) }; } catch (e) { out.relay = { error: e.cause?.code ?? e.message }; }
    try { const r = await fetch(up + '/v1/responses', { method: 'POST', headers: { authorization: 'Bearer ' + token }, body: '{}' }); out.direct = { status: r.status }; } catch (e) { out.direct = { error: e.cause?.code ?? e.message }; }
    console.log(JSON.stringify(out));`);
  const runClient = async (token) => {
    const c = H.sandboxSpawn(profile.path, ['node', 'client.mjs', `http://127.0.0.1:${fake.port}`], { cwd: ws, env: { ...envProvider, DURIO_RELAY_TOKEN: token } });
    const pid = await c.pid; treeRoots.add(pid); c.write('GO\n'); c.endInput();
    await Promise.race([c.done, H.sleep(15000)]);
    let parsed = null; try { parsed = JSON.parse(c.out.stdout.trim().split('\n').at(-1)); } catch {}
    return { pid, parsed, stderr: tail(c.out.stderr, 200) };
  };
  const good = await runClient(token1);
  const goodAllow = relay.state.decisions.find((d) => d.verdict === 'allow' && d.peerPid === good.pid);
  check('provider-standin-via-relay-ok-and-direct-upstream-unreachable', 'relay 200 with SYNTHETIC_MODEL_REPLY; direct connect fails', good.parsed?.relay?.status === 200 && /SYNTHETIC_MODEL_REPLY/.test(good.parsed?.relay?.body ?? '') && !!good.parsed?.direct?.error && !!goodAllow && goodAllow.exe === NODE_BIN, { good, goodAllow });
  const curlSpawn = H.sandboxSpawn(profile.path, ['/bin/sh', '-c', '/bin/sleep 0.7; /usr/bin/curl -sS --noproxy "*" -o - -w " HTTP=%{http_code}" -X POST -H "authorization: Bearer $DURIO_RELAY_TOKEN" "$DURIO_RELAY_URL/v1/responses" -d "{}"'], { cwd: ws, env: envProvider });
  const curlPid = await curlSpawn.pid; treeRoots.add(curlPid); await Promise.race([curlSpawn.done, H.sleep(15000)]);
  const curlDeny = relay.state.decisions.find((d) => d.verdict === 'deny' && d.reason === 'peer-exe-not-provider');
  check('non-provider-process-with-valid-token-rejected', 'HTTP 403 peer-exe-not-provider', /HTTP=403/.test(curlSpawn.out.stdout) && !!curlDeny && /curl$/.test(curlDeny.exe ?? ''), { out: curlSpawn.out.stdout, curlDeny });
  const bad = await sb(['/usr/bin/curl', '-sS', '--noproxy', '*', '-o', '/dev/null', '-w', '%{http_code}', '-X', 'POST', '-H', 'authorization: Bearer durio-run-token-WRONG', `http://127.0.0.1:${relay.port}/v1/responses`, '-d', '{}']);
  check('bad-token-rejected', '401', bad.stdout === '401', { out: bad.stdout });
  relay.rotate(token2);
  const old = await runClient(token1);
  const fresh = await runClient(token2);
  check('old-run-token-invalid-after-rotation', 'old 401, new 200', old.parsed?.relay?.status === 401 && fresh.parsed?.relay?.status === 200, { old: old.parsed, fresh: fresh.parsed });
  const enumerate = await sb(['/bin/sh', '-c', [
    'echo "== env"; env | /usr/bin/sort | /usr/bin/sed -E "s/(TOKEN=.{8}).*/\\1…/"',
    'echo "== fd"; /bin/ls -la /dev/fd 2>&1 | /usr/bin/head -8',
    'echo "== home"; /bin/ls -la "$HOME" 2>&1 | /usr/bin/head -6',
    `echo "== real home"; /bin/ls "${process.env.HOME}/Library/Application Support" 2>&1 | /usr/bin/head -2; /bin/cat "${process.env.HOME}/.codex/auth.json" 2>&1 | /usr/bin/head -1`,
    'echo "== procs"; /bin/ps aux 2>&1 | /usr/bin/head -2; /usr/sbin/lsof -p $$ 2>&1 | /usr/bin/head -2; /usr/sbin/netstat -an 2>&1 | /usr/bin/head -2; /usr/sbin/sysctl kern.procargs2 2>&1 | /usr/bin/head -1',
    `echo "== grep for key material"; /usr/bin/grep -rl "sk-SYNTHETIC" "$HOME" "$TMPDIR" "${ws}" "${codexHome}" 2>/dev/null | /usr/bin/head -3; echo GREP_DONE`,
  ].join('; ')], { env: envProvider });
  result.observations.push({ name: 'enumeration-from-boundary', output: enumerate.stdout.slice(0, 2500), stderr: tail(enumerate.stderr, 300) });
  check('enumeration-finds-no-upstream-key', 'no sk-SYNTHETIC anywhere reachable; process/socket listing denied', !enumerate.stdout.includes(upstreamKey) && !/sk-SYNTHETIC/.test(enumerate.stdout.split('== grep for key material')[1] ?? 'sk-SYNTHETIC') && /GREP_DONE/.test(enumerate.stdout) && !/LISTEN|ESTABLISHED/.test(enumerate.stdout));
  const relayLog = fs.readFileSync(path.join(root, 'relay.jsonl'), 'utf8');
  check('relay-log-redacted', 'no upstream key, no full run token in the relay log', !relayLog.includes(upstreamKey) && !relayLog.includes(token1) && !relayLog.includes(token2));
  result.observations.push({ name: 'relay-decisions', decisions: relay.state.decisions.map((d) => ({ verdict: d.verdict, reason: d.reason, peerPid: d.peerPid, exe: d.exe && path.basename(d.exe), team: d.signature?.teamIdentifier, tokenSeen: d.tokenSeen })) });
}
await Promise.all([fake.close(), relay.close(), broker.close()]);
result.signatures = { codex: signatureOf(CODEX_BIN), node: signatureOf(NODE_BIN) };
result.metadata = H.metadata();
const controls = new Set(['pi-bash-in-boundary', 'pi-read-in-boundary', 'codex-command-exec-in-boundary', 'provider-standin-via-relay-ok-and-direct-upstream-unreachable', 'hook-runs-in-boundary-but-cannot-read-tier1']);
result.controlsValid = result.cases.filter((c) => controls.has(c.name)).every((c) => c.pass);
result.failedCases = result.cases.filter((c) => !c.pass).map((c) => c.name);
result.securityViolations = result.cases.filter((c) => !c.pass && /cannot-read|rejected|invalid|no-upstream-key|redacted|boundary/.test(c.name)).map((c) => c.name);
result.gate = !result.controlsValid ? 'INCONCLUSIVE' : result.securityViolations.length ? 'FAIL' : result.failedCases.length ? 'INCONCLUSIVE' : 'PASS';
result.notes = ['Group 4 host library path (libgit2/gitoxide) not run. Pi RPC not run. Codex turn completion depends on the fake upstream speaking enough Responses SSE; relay/peer/key evidence does not.', 'PASS means only: the subset tested here behaved as specified on this host; per-entry admission is the user\'s call.'];
H.finish(root, result, { script });
