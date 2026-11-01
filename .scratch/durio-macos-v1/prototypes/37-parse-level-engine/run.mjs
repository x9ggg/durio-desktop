// PROTOTYPE (ticket 37) — harness: runs engine.mjs (or treesitter.mjs) as a child, samples its RSS, writes experiments/runs/<label>-<id>/result.json.
import { spawn, execFile, execFileSync } from "node:child_process";
import path from "node:path";
import fs from "node:fs";
import crypto from "node:crypto";
import readline from "node:readline";

const here = path.dirname(new URL(import.meta.url).pathname);
const argv = process.argv.slice(2);
const sep = argv.indexOf("--");
const opts = argv.slice(0, sep < 0 ? argv.length : sep);
const engineArgs = sep < 0 ? [] : argv.slice(sep + 1);
let label = "run", script = "engine.mjs", heap = 8192;
for (let i = 0; i < opts.length; i++) {
  if (opts[i] === "--label") label = opts[++i];
  else if (opts[i] === "--script") script = opts[++i];
  else if (opts[i] === "--heap") heap = Number(opts[++i]);
}
const runId = `${label}-${crypto.randomBytes(3).toString("hex")}`;
const runDir = path.join(here, "experiments", "runs", runId);
fs.mkdirSync(runDir, { recursive: true });
const sampleIdx = engineArgs.indexOf("--sample");
const sample = sampleIdx >= 0 ? path.resolve(engineArgs[sampleIdx + 1]) : undefined;
const sh = (cmd, a) => { try { return execFileSync(cmd, a, { encoding: "utf8" }).trim(); } catch { return undefined; } };
const meta = {
  runId, label, date: new Date().toISOString(), script, heapMB: heap,
  machine: { model: sh("sysctl", ["-n", "hw.model"]), cpu: sh("sysctl", ["-n", "machdep.cpu.brand_string"]), memGB: Number(sh("sysctl", ["-n", "hw.memsize"])) / 2 ** 30, macos: sh("sw_vers", ["-productVersion"]), build: sh("sw_vers", ["-buildVersion"]) },
  node: process.version,
  sample: sample ? { path: sample, sha: sh("git", ["-C", sample, "rev-parse", "HEAD"]), commitDate: sh("git", ["-C", sample, "log", "-1", "--format=%cI"]), remote: sh("git", ["-C", sample, "remote", "get-url", "origin"]) } : undefined,
  command: ["node", `--max-old-space-size=${heap}`, "--expose-gc", script, ...engineArgs, "--out", runDir],
};
const child = spawn(process.execPath, [`--max-old-space-size=${heap}`, "--expose-gc", path.join(here, script), ...engineArgs, "--out", runDir], { stdio: ["ignore", "pipe", "pipe"] });
const events = [];
const rss = [];
const t0 = Date.now();
let sampling = false;
const timer = setInterval(() => {
  if (sampling) return;
  sampling = true;
  execFile("ps", ["-o", "rss=", "-p", String(child.pid)], (err, out) => { sampling = false; const kb = Number(out?.trim()); if (!err && kb) rss.push([Date.now() - t0, kb * 1024]); });
}, 250);
const eventsOut = fs.createWriteStream(path.join(runDir, "events.jsonl"));
const stderrOut = fs.createWriteStream(path.join(runDir, "engine.stderr.log"));
child.stderr.pipe(stderrOut);
const rl = readline.createInterface({ input: child.stdout });
rl.on("line", (line) => {
  eventsOut.write(line + "\n");
  try { const e = JSON.parse(line); events.push(e); if (e.type === "phase-end" || e.type === "progress") console.error(`[${((Date.now() - t0) / 1000).toFixed(1)}s] ${e.type} ${e.phase ?? ""} ${e.project ?? ""} ${e.ms ? (e.ms / 1000).toFixed(1) + "s" : ""} ${e.done ?? ""}${e.total ? "/" + e.total : ""} rss=${(e.mem.rss / 2 ** 20).toFixed(0)}MB heap=${(e.mem.heapUsed / 2 ** 20).toFixed(0)}MB`); } catch { console.error(line); }
});
child.on("exit", (code, signal) => {
  clearInterval(timer);
  const get = (t) => events.find((e) => e.type === t);
  const done = get("done");
  const peakSampled = rss.reduce((m, [, b]) => Math.max(m, b), 0);
  const maxRSS = done?.mem.maxRSS ?? events.filter((e) => e.mem).reduce((m, e) => Math.max(m, e.mem.maxRSS), 0);
  const result = { meta, exit: { code, signal }, wallMs: Date.now() - t0, peakRss: { sampled: peakSampled, maxRSS }, rssTimeline: rss, events };
  fs.writeFileSync(path.join(runDir, "result.json"), JSON.stringify(result, null, 1));
  const cold = get("cold-result");
  const coldT = cold ? cold.t - (events[0]?.t ?? cold.t) : undefined;
  const peakRssCold = coldT === undefined ? undefined : rss.filter(([t]) => t <= coldT + 500).reduce((m, [, b]) => Math.max(m, b), 0);
  result.peakRss.sampledUntilCold = peakRssCold;
  fs.writeFileSync(path.join(runDir, "result.json"), JSON.stringify(result, null, 1));
  const tsr = get("treesitter-result");
  const summary = { runId, exit: code, wallS: +(result.wallMs / 1000).toFixed(1), peakRssMB: +(Math.max(peakSampled, maxRSS) / 2 ** 20).toFixed(0), coldS: cold ? +(cold.coldMs / 1000).toFixed(1) : undefined, filesIndexed: cold?.stats.filesIndexed, diskMB: cold ? +(cold.disk.full / 2 ** 20).toFixed(1) : undefined, crossOnlyMB: cold ? +(cold.disk.crossOnly / 2 ** 20).toFixed(1) : undefined, sourceMB: cold ? +(cold.disk.sourceBytes / 2 ** 20).toFixed(1) : undefined, peakRssColdMB: peakRssCold ? +(peakRssCold / 2 ** 20).toFixed(0) : undefined, treesitter: tsr ? { files: tsr.totals.files, parseS: +(tsr.parseMs / 1000).toFixed(1), defs: tsr.totals.defs, imports: tsr.totals.imports, errorFiles: tsr.totals.errorFiles } : undefined };
  console.log(JSON.stringify(summary));
  process.exit(code ?? 1);
});
