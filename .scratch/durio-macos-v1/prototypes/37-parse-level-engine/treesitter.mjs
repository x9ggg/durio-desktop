// PROTOTYPE (ticket 37) — symbol-level pass with web-tree-sitter (wasm): parse every source file, count definitions/imports via queries, record parse errors.
import path from "node:path";
import fs from "node:fs";
import { createRequire } from "node:module";
import { Parser, Language, Query } from "web-tree-sitter";
import { listSourceFiles } from "./lib/config.mjs";
import { emit, mem, now, phase } from "./lib/measure.mjs";

const require = createRequire(import.meta.url);
const args = process.argv.slice(2);
const arg = (k) => { const i = args.indexOf(k); return i >= 0 ? args[i + 1] : undefined; };
const sample = path.resolve(arg("--sample"));
const out = path.resolve(arg("--out"));
fs.mkdirSync(out, { recursive: true });

const PATTERNS = {
  ts: [
    "(function_declaration name: (identifier) @def.function)", "(function_signature name: (identifier) @def.function)",
    "(class_declaration name: (type_identifier) @def.class)", "(abstract_class_declaration name: (type_identifier) @def.class)",
    "(interface_declaration name: (type_identifier) @def.interface)", "(type_alias_declaration name: (type_identifier) @def.type)",
    "(enum_declaration name: (identifier) @def.enum)", "(method_definition name: (property_identifier) @def.method)",
    "(method_signature name: (property_identifier) @def.method)", "(variable_declarator name: (identifier) @def.variable)",
    "(import_statement source: (string) @import)", "(export_statement source: (string) @import)",
    "(call_expression function: (import) arguments: (arguments (string) @import))",
  ],
  js: [
    "(function_declaration name: (identifier) @def.function)", "(class_declaration name: (identifier) @def.class)",
    "(method_definition name: (property_identifier) @def.method)", "(variable_declarator name: (identifier) @def.variable)",
    "(import_statement source: (string) @import)", "(export_statement source: (string) @import)",
    "(call_expression function: (import) arguments: (arguments (string) @import))",
    "(call_expression function: (identifier) @fn arguments: (arguments (string) @import) (#eq? @fn \"require\"))",
  ],
};

function compileQuery(lang, patterns) {
  const ok = [], failed = [];
  for (const p of patterns) { try { new Query(lang, p); ok.push(p); } catch (e) { failed.push({ pattern: p, error: String(e.message).slice(0, 120) }); } }
  return { query: new Query(lang, ok.join("\n")), failed };
}

emit("meta", { engine: "web-tree-sitter", sample, node: process.version, pid: process.pid });
const { result: langs, ms: initMs } = await phase("ts-init", async () => {
  await Parser.init();
  const load = (pkg, file) => Language.load(path.join(path.dirname(require.resolve(`${pkg}/package.json`)), file));
  const [typescript, tsx, javascript] = await Promise.all([load("tree-sitter-typescript", "tree-sitter-typescript.wasm"), load("tree-sitter-typescript", "tree-sitter-tsx.wasm"), load("tree-sitter-javascript", "tree-sitter-javascript.wasm")]);
  return { typescript, tsx, javascript };
});
const queries = { typescript: compileQuery(langs.typescript, PATTERNS.ts), tsx: compileQuery(langs.tsx, PATTERNS.ts), javascript: compileQuery(langs.javascript, PATTERNS.js) };
emit("queries", { failed: Object.fromEntries(Object.entries(queries).map(([k, v]) => [k, v.failed])) });
const langFor = (f) => (f.endsWith(".tsx") ? "tsx" : /\.(ts|mts|cts)$/.test(f) ? "typescript" : "javascript");
const files = listSourceFiles(sample);
const parser = new Parser();
const totals = { files: 0, bytes: 0, defs: 0, imports: 0, errorFiles: 0, noTree: 0, byLang: {}, errorFileList: [] };
const { ms: parseMs } = await phase("ts-parse", () => {
  for (const f of files) {
    const lang = langFor(f);
    const text = fs.readFileSync(f, "utf8");
    parser.setLanguage(langs[lang]);
    const tree = parser.parse(text);
    const bl = (totals.byLang[lang] ??= { files: 0, bytes: 0, defs: 0, imports: 0, errorFiles: 0 });
    totals.files++; bl.files++; totals.bytes += Buffer.byteLength(text); bl.bytes += Buffer.byteLength(text);
    if (!tree) { totals.noTree++; continue; }
    const root = tree.rootNode;
    const hasError = typeof root.hasError === "function" ? root.hasError() : root.hasError;
    if (hasError) {
      totals.errorFiles++; bl.errorFiles++;
      if (totals.errorFileList.length < 50) {
        const q = new Query(langs[lang], "(ERROR) @e");
        const first = q.captures(root)[0]?.node;
        totals.errorFileList.push({ file: path.relative(sample, f), firstError: first ? { line: first.startPosition.row + 1, text: first.text.slice(0, 80) } : "MISSING only" });
      }
    }
    for (const c of queries[lang].query.captures(root)) { if (c.name.startsWith("def.")) { totals.defs++; bl.defs++; } else if (c.name === "import") { totals.imports++; bl.imports++; } }
    tree.delete();
    if (totals.files % 500 === 0) emit("progress", { done: totals.files, total: files.length, mem: mem() });
  }
});
emit("treesitter-result", { initMs, parseMs, totals, mem: mem() });
emit("done", { totalMs: initMs + parseMs, mem: mem() });
