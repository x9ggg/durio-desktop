// PROTOTYPE (ticket 37) — LanguageServiceHost over the disk: the host owns file versions (durio's "only the disk version counts").
import ts from "typescript";
import fs from "node:fs";

export function createRegistry() {
  return ts.createDocumentRegistry(ts.sys.useCaseSensitiveFileNames, process.cwd());
}

export function createProjectService(spec, registry) {
  const versions = new Map();
  let projectVersion = 1;
  let fileNames = [...spec.fileNames];
  const host = {
    getCompilationSettings: () => spec.options,
    getScriptFileNames: () => fileNames,
    getScriptVersion: (f) => String(versions.get(f) ?? 1),
    getScriptSnapshot: (f) => {
      let text;
      try { text = fs.readFileSync(f, "utf8"); } catch { return undefined; }
      return ts.ScriptSnapshot.fromString(text);
    },
    getCurrentDirectory: () => spec.rootDir,
    getDefaultLibFileName: (o) => ts.getDefaultLibFilePath(o),
    getProjectVersion: () => String(projectVersion),
    getProjectReferences: () => spec.projectReferences,
    useSourceOfProjectReferenceRedirect: () => true,
    useCaseSensitiveFileNames: () => ts.sys.useCaseSensitiveFileNames,
    fileExists: ts.sys.fileExists,
    readFile: ts.sys.readFile,
    readDirectory: ts.sys.readDirectory,
    directoryExists: ts.sys.directoryExists,
    getDirectories: ts.sys.getDirectories,
    realpath: ts.sys.realpath,
  };
  const ls = ts.createLanguageService(host, registry);
  return {
    spec,
    ls,
    host,
    bump(file) { versions.set(file, (versions.get(file) ?? 1) + 1); projectVersion++; },
    program() { return ls.getProgram(); },
  };
}
