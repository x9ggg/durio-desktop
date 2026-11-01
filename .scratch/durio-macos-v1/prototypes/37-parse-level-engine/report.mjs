// PROTOTYPE (ticket 37) — prints a Markdown summary of one or more experiments/runs/<id>/result.json files.
import fs from "node:fs";
import path from "node:path";
const MB = (b) => (b == null ? "—" : (b / 2 ** 20).toFixed(0));
const S = (ms) => (ms == null ? "—" : (ms / 1000).toFixed(1));
for (const dir of process.argv.slice(2)) {
  const r = JSON.parse(fs.readFileSync(path.join(dir, "result.json"), "utf8"));
  const get = (t) => r.events.find((e) => e.type === t);
  const cold = get("cold-result"), inc = get("incremental-result"), q = get("queries-result"), tsr = get("treesitter-result"), projects = get("projects");
  console.log(`## ${r.meta.runId} (${r.meta.label})\n`);
  console.log(`- sample: ${r.meta.sample?.remote ?? r.meta.sample?.path} @ ${r.meta.sample?.sha?.slice(0, 12)} (${r.meta.sample?.commitDate}); machine ${r.meta.machine.model} / macOS ${r.meta.machine.macos}; node ${r.meta.node}; exit ${r.exit.code}; wall ${S(r.wallMs)} s`);
  console.log(`- peak RSS: sampled ${MB(r.peakRss.sampled)} MB, maxRSS ${MB(r.peakRss.maxRSS)} MB, sampled until cold-result ${MB(r.peakRss.sampledUntilCold)} MB; heap limit ${r.meta.heapMB} MB`);
  const phases = r.events.filter((e) => e.type === "phase-end");
  if (phases.length) console.log(`- heap after GC at phase ends: max ${MB(Math.max(...phases.map((e) => e.mem.heapUsed)))} MB (${phases.map((e) => `${e.phase}${e.project ? ":" + e.project.split("/").slice(-2, -1)[0] : ""}=${MB(e.mem.heapUsed)}`).slice(0, 6).join(", ")}${phases.length > 6 ? ", …" : ""}); external max ${MB(Math.max(...phases.map((e) => e.mem.external)))} MB`);
  if (projects) console.log(`- projects: ${projects.count} (${projects.projects.filter((p) => p.solution).length} solution, ${projects.projects.filter((p) => p.error).length} unreadable); root files total ${projects.projects.reduce((a, p) => a + p.rootFiles, 0)}`);
  if (cold) {
    const s = cold.stats;
    console.log(`- cold build: ${S(cold.coldMs)} s total; program ${S(cold.perProject.reduce((a, p) => a + (p.programMs ?? 0), 0))} s, extract ${S(cold.perProject.reduce((a, p) => a + (p.extractMs ?? 0), 0))} s`);
    console.log(`- files indexed ${s.filesIndexed} (source ${MB(s.sourceBytes)} MB), external files touched ${s.filesExternal}, parse-error files ${s.parseErrorFiles}`);
    console.log(`- identifiers: refs ${s.refs} (cross-file ${s.refsCrossFile}, unresolved ${s.refsUnresolved} = ${(100 * s.refsUnresolved / Math.max(1, s.refs)).toFixed(2)} %), defs ${s.defs}, symbols ${s.symbols}`);
    console.log(`- calls ${s.calls} (resolved ${s.callsResolved} = ${(100 * s.callsResolved / Math.max(1, s.calls)).toFixed(1)} %); imports ${s.imports} (internal ${s.importsInternal}, external ${s.importsExternal}, unresolved ${s.importsUnresolved})`);
    console.log(`- disk: full index ${(cold.disk.full / 2 ** 20).toFixed(1)} MB (${(cold.disk.full / Math.max(1, cold.disk.sourceBytes)).toFixed(2)} × source), cross-file-only ${(cold.disk.crossOnly / 2 ** 20).toFixed(1)} MB (${(cold.disk.crossOnly / Math.max(1, cold.disk.sourceBytes)).toFixed(2)} × source)`);
    console.log(`- by kind: ${s.byKind.map((k) => `${k.kind}: ${k.files} files, unresolved ${(100 * k.unresolved / Math.max(1, k.identifiers)).toFixed(2)} %, parse-error ${k.parse_error_files}`).join("; ")}`);
    if (cold.perProject.length > 1 || cold.perProject[0]?.counts) {
      console.log(`\n| project | root files | program files (internal/external) | program s | extract s | unresolved imports | errors | heap after GC MB | RSS after MB |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- |`);
      for (const p of cold.perProject) console.log(`| ${p.name} | ${p.counts?.rootFiles ?? "—"} | ${p.counts ? `${p.counts.all} (${p.counts.internal}/${p.counts.external}${p.counts.dup ? `, ${p.counts.dup} dup` : ""})` : p.skipped} | ${S(p.programMs)} | ${S(p.extractMs)} | ${p.unresolvedImports ?? "—"} | ${p.errorCount ?? "—"} | ${MB(p.memAfter?.heapUsed)} | ${MB(p.memAfter?.rss)} |`);
    }
  }
  if (inc) {
    console.log(`\n| scenario | n | file-only P50 / max s | with dependents P50 / max s | program P50 / max s | dependents P50 / max |\n| --- | --- | --- | --- | --- | --- |`);
    for (const [k, v] of Object.entries(inc.byScenario)) console.log(`| ${k} | ${v.n} | ${S(v.fileOnlyMs.p50)} / ${S(v.fileOnlyMs.max)} | ${S(v.withDependentsMs.p50)} / ${S(v.withDependentsMs.max)} | ${S(v.programMs.p50)} / ${S(v.programMs.max)} | ${v.dependents.p50} / ${v.dependents.max} |`);
    console.log(`\ntargets: ${inc.targets.map((t) => `${t.file} (${t.group}, ${t.dependents} dependents)`).join("; ")}`);
  }
  if (q) {
    console.log(`\n| symbol | kind | file | LS findReferences ms | LS refs/files | index refs/files | call hierarchy ms | incoming |\n| --- | --- | --- | --- | --- | --- | --- | --- |`);
    for (const w of q.warm) console.log(`| ${w.symbol} | ${w.kind} | ${w.file}:${w.line} | ${w.findMs.toFixed(0)} | ${w.lsRefs}/${w.lsFiles} | ${w.dbRefs}/${w.dbFiles} | ${w.callHierarchyMs?.toFixed(0) ?? "—"} | ${w.incomingCalls ?? "—"} |`);
    for (const f of q.fresh) console.log(`\nfresh engine (${f.project}): first findReferences ${S(f.firstQueryMs)} s (program creation included), second ${f.secondQueryMs.toFixed(0)} ms, refs ${f.lsRefs}, RSS +${f.rssDeltaMB.toFixed(0)} MB`);
  }
  if (tsr) console.log(`- tree-sitter: init ${S(tsr.initMs)} s, parse ${S(tsr.parseMs)} s for ${tsr.totals.files} files (${MB(tsr.totals.bytes)} MB); defs ${tsr.totals.defs}, imports ${tsr.totals.imports}, files with ERROR/MISSING ${tsr.totals.errorFiles}, no tree ${tsr.totals.noTree}; by lang ${JSON.stringify(tsr.totals.byLang)}`);
  console.log("");
}
