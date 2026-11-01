// PROTOTYPE (ticket 37) — single-file change scenarios measured on a warm engine: program update, re-extraction of the file and of its direct dependents.
import fs from "node:fs";
import path from "node:path";
import { extractFile } from "./extract.mjs";
import { now, emit, mem } from "./measure.mjs";

function renameFirstExport(text) {
  const m = /export (?:default )?(?:async )?function\s+(\w+)|export const (\w+)/.exec(text);
  const name = m?.[1] ?? m?.[2];
  if (!name) return null;
  return text.replace(new RegExp(`\\b${name}\\b`, "g"), `${name}Renamed`);
}

const SCENARIOS = [
  { name: "touch-same-content", edit: (t) => t },
  { name: "local-statement", edit: (t) => `${t}\nconst __durioProbe = 1;\n` },
  { name: "add-export", edit: (t, f) => `${t}\nexport function __durioProbeFn() { return ${/\.tsx?$/.test(f) ? "1 as number" : "1"}; }\n` },
  { name: "rename-export", edit: (t) => renameFirstExport(t) },
];

function pct(values, p) {
  if (!values.length) return undefined;
  const s = [...values].sort((a, b) => a - b);
  return s[Math.min(s.length - 1, Math.floor((s.length - 1) * p))];
}

export async function runIncremental({ sampleRoot, built, store, perGroup = 3, seed = 37 }) {
  const { services, classify, indexed } = built;
  const svcByName = new Map(services.map((s) => [s.name, s]));
  const svcOfFile = (f) => svcByName.get(indexed.get(f));
  const bumpAll = (f) => { for (const s of services) s.bump(f); };
  const rel = (p) => path.relative(sampleRoot, p);
  const top = store.topDependedFiles(perGroup).map((r) => r.path).filter(svcOfFile);
  const rest = store.topDependedFiles(100000).map((r) => r.path).filter((p) => !top.includes(p) && svcOfFile(p));
  let x = seed;
  const rand = () => { x = (x * 1103515245 + 12345) & 0x7fffffff; return x / 0x7fffffff; };
  const random = [];
  while (random.length < perGroup && rest.length) random.push(rest.splice(Math.floor(rand() * rest.length), 1)[0]);
  const targets = [...top.map((f) => ({ file: f, group: "top-depended" })), ...random.map((f) => ({ file: f, group: "random" }))];
  const results = [];

  const reindex = (file) => {
    const svc = svcOfFile(file);
    const program = svc.program();
    const sf = program.getSourceFile(file);
    if (!sf) return false;
    const ex = extractFile({ program, checker: program.getTypeChecker(), sourceFile: sf, classify });
    ex.size = Buffer.byteLength(sf.text);
    store.replaceFile(ex, { project: svc.name });
    return true;
  };

  for (const { file, group } of targets) {
    for (const sc of SCENARIOS) {
      const svc = svcOfFile(file);
      const original = fs.readFileSync(file, "utf8");
      const edited = sc.edit(original, file);
      if (edited == null) { results.push({ file: rel(file), group, scenario: sc.name, skipped: "no export to rename" }); continue; }
      const deps = store.dependentsOf(file);
      const t0 = now();
      fs.writeFileSync(file, edited);
      bumpAll(file);
      const tp = now();
      const program = svc.program();
      const programMs = now() - tp;
      const tf = now();
      const ok = reindex(file);
      const fileMs = now() - tf;
      const td = now();
      let depFiles = 0;
      for (const d of deps) if (reindex(d)) depFiles++;
      const depsMs = now() - td;
      const totalMs = now() - t0;
      const tr = now();
      fs.writeFileSync(file, original);
      bumpAll(file);
      reindex(file);
      for (const d of deps) reindex(d);
      const restoreMs = now() - tr;
      const row = { file: rel(file), group, scenario: sc.name, bytes: Buffer.byteLength(original), dependents: deps.length, depFilesReindexed: depFiles, fileFound: ok, sameProgram: program === svc.program(), programMs, fileMs, depsMs, totalMs, fileOnlyMs: programMs + fileMs, restoreMs, mem: mem() };
      results.push(row);
      emit("incremental", row);
    }
  }
  const byScenario = {};
  for (const sc of SCENARIOS) {
    const rows = results.filter((r) => r.scenario === sc.name && !r.skipped);
    byScenario[sc.name] = {
      n: rows.length,
      fileOnlyMs: { p50: pct(rows.map((r) => r.fileOnlyMs), 0.5), max: Math.max(...rows.map((r) => r.fileOnlyMs), 0) },
      withDependentsMs: { p50: pct(rows.map((r) => r.totalMs), 0.5), max: Math.max(...rows.map((r) => r.totalMs), 0) },
      programMs: { p50: pct(rows.map((r) => r.programMs), 0.5), max: Math.max(...rows.map((r) => r.programMs), 0) },
      dependents: { p50: pct(rows.map((r) => r.dependents), 0.5), max: Math.max(...rows.map((r) => r.dependents), 0) },
    };
  }
  return { targets: targets.map((t) => ({ file: rel(t.file), group: t.group, dependents: store.dependentsOf(t.file).length })), results, byScenario };
}
