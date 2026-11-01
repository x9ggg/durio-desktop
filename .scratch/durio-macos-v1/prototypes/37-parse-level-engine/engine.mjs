// PROTOTYPE (ticket 37) — engine child process: builds the parse-level index for one sample and emits JSON-line events. Run through run.mjs.
import path from "node:path";
import fs from "node:fs";
import ts from "typescript";
import { discoverProjects } from "./lib/config.mjs";
import { openStore } from "./lib/store.mjs";
import { coldBuild } from "./lib/index-build.mjs";
import { emit, mem, now } from "./lib/measure.mjs";

function parseArgs(argv) {
  const a = { configs: [], mode: new Set(["cold"]), inferred: false };
  for (let i = 0; i < argv.length; i++) {
    const k = argv[i];
    if (k === "--sample") a.sample = path.resolve(argv[++i]);
    else if (k === "--out") a.out = path.resolve(argv[++i]);
    else if (k === "--config") a.configs.push(argv[++i]);
    else if (k === "--inferred") a.inferred = true;
    else if (k === "--mode") a.mode = new Set(argv[++i].split(","));
    else if (k === "--dispose") a.dispose = true;
    else if (k === "--option") (a.options ??= []).push(argv[++i]);
    else if (k === "--shards") a.shards = Number(argv[++i]);
    else if (k === "--shard-by-dir") a.shardByDir = Number(argv[++i] ?? 1);
    else throw new Error(`unknown arg ${k}`);
  }
  if (!a.sample || !a.out) throw new Error("--sample and --out are required");
  return a;
}

const args = parseArgs(process.argv.slice(2));
fs.mkdirSync(args.out, { recursive: true });
emit("meta", { typescript: ts.version, node: process.version, sample: args.sample, configs: args.configs, inferred: args.inferred, mode: [...args.mode], pid: process.pid });

const t0 = now();
let projects = discoverProjects(args.sample, { configs: args.configs, inferred: args.inferred });
// Degradation levers: compiler option overrides (e.g. --option types=) and sharding one project into several programs.
if (args.options?.length) {
  const parse = (v) => (v === "" ? [] : v === "true" ? true : v === "false" ? false : /^-?\d+$/.test(v) ? Number(v) : v.includes(",") ? v.split(",") : v);
  for (const kv of args.options) { const [k, v] = kv.split("="); for (const p of projects) p.options = { ...p.options, [k]: parse(v ?? "") }; }
  emit("option-overrides", { options: args.options });
}
if (args.shards || args.shardByDir) {
  const out = [];
  for (const p of projects) {
    if (p.solution || p.error) { out.push(p); continue; }
    const groups = new Map();
    for (const f of p.fileNames) {
      const relp = path.relative(p.rootDir, f).split(path.sep);
      const key = args.shards ? String([...f].reduce((h, c) => (h * 31 + c.charCodeAt(0)) >>> 0, 7) % args.shards) : relp.slice(0, Math.min(relp.length - 1, args.shardByDir)).join("/") || ".";
      (groups.get(key) ?? groups.set(key, []).get(key)).push(f);
    }
    for (const [key, files] of groups) out.push({ ...p, name: `${p.name}#${key}`, configPath: `${p.configPath}#${key}`, fileNames: files });
  }
  projects = out;
  emit("sharding", { shards: projects.length, mode: args.shards ? `hash:${args.shards}` : `dir:${args.shardByDir}` });
}
emit("projects", { count: projects.length, projects: projects.map((p) => ({ name: path.relative(args.sample, p.configPath ?? p.name), kind: p.kind, solution: p.solution, error: p.error, rootFiles: p.fileNames.length, references: p.projectReferences?.length ?? 0, errors: p.errors?.length ?? 0 })) });

const store = openStore(path.join(args.out, "index.sqlite"));
store.setMeta("typescript", ts.version);
const built = await coldBuild({ sampleRoot: args.sample, projects, store, dispose: !!args.dispose });
const coldMs = now() - t0;
const stats = store.stats();
const sizeFull = store.sizeOnDisk();
const sizeCross = store.writeCrossOnlyVariant(path.join(args.out, "index-cross.sqlite"));
emit("cold-result", { coldMs, perProject: built.perProject, stats, fileErrors: built.fileErrors, disk: { full: sizeFull, crossOnly: sizeCross, sourceBytes: stats.sourceBytes }, mem: mem({ gc: true }) });

if (args.mode.has("incremental")) {
  const { runIncremental } = await import("./lib/incremental.mjs");
  const r = await runIncremental({ sampleRoot: args.sample, built, store });
  emit("incremental-result", r);
}
if (args.mode.has("queries")) {
  const { runQueries } = await import("./lib/ls-queries.mjs");
  const r = await runQueries({ sampleRoot: args.sample, built, store });
  emit("queries-result", r);
}
store.close();
emit("done", { totalMs: now() - t0, mem: mem() });
