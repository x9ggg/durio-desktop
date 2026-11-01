// PROTOTYPE (ticket 37) — per-file extraction of resolved references, definitions, call edges and module imports via the TypeScript checker.
import ts from "typescript";

const SPECIAL = new Set(["undefined", "arguments", "globalThis"]);

export function symbolKind(flags) {
  const F = ts.SymbolFlags;
  if (flags & F.Class) return "class";
  if (flags & F.Interface) return "interface";
  if (flags & F.TypeAlias) return "type";
  if (flags & F.Enum) return "enum";
  if (flags & F.EnumMember) return "enum-member";
  if (flags & F.Function) return "function";
  if (flags & F.Method) return "method";
  if (flags & F.Constructor) return "constructor";
  if (flags & F.Accessor) return "accessor";
  if (flags & F.Property) return "property";
  if (flags & F.TypeParameter) return "type-parameter";
  if (flags & F.Variable) return flags & F.FunctionScopedVariable ? "var" : "variable";
  if (flags & F.Module) return "module";
  if (flags & F.Alias) return "alias";
  return "other";
}

export function declarationKey(decl) {
  const sf = decl.getSourceFile();
  const name = ts.getNameOfDeclaration(decl);
  const start = (name ?? decl).getStart(sf);
  return { file: sf.fileName, start, line: sf.getLineAndCharacterOfPosition(start).line + 1, name: name ? name.getText(sf) : "<anonymous>" };
}

function canonicalDeclaration(sym, isInternal) {
  const decls = sym.declarations;
  if (!decls?.length) return undefined;
  return decls.find((d) => isInternal(d.getSourceFile().fileName)) ?? decls[0];
}

function isExported(sym) {
  return !!(sym.parent && sym.parent.flags & ts.SymbolFlags.Module) || !!(sym.flags & ts.SymbolFlags.ExportValue);
}

const FUNCTION_LIKE = new Set([
  ts.SyntaxKind.FunctionDeclaration, ts.SyntaxKind.MethodDeclaration, ts.SyntaxKind.Constructor, ts.SyntaxKind.GetAccessor,
  ts.SyntaxKind.SetAccessor, ts.SyntaxKind.FunctionExpression, ts.SyntaxKind.ArrowFunction,
]);

function enclosingFunction(node) {
  let p = node.parent;
  while (p) { if (FUNCTION_LIKE.has(p.kind)) return p; p = p.parent; }
  return undefined;
}

// Name node that identifies a function-like node: its own name, the variable/property it is assigned to, or the class for constructors.
function functionNameNode(fn) {
  if (ts.isConstructorDeclaration(fn)) return ts.getNameOfDeclaration(fn.parent);
  let name = ts.getNameOfDeclaration(fn);
  if (name) return name;
  const p = fn.parent;
  if (p && (ts.isVariableDeclaration(p) || ts.isPropertyAssignment(p) || ts.isPropertyDeclaration(p)) && p.initializer === fn) return ts.getNameOfDeclaration(p);
  if (p && ts.isBinaryExpression(p) && p.right === fn && p.operatorToken.kind === ts.SyntaxKind.EqualsToken) return p.left;
  return undefined;
}

export function extractFile({ program, checker, sourceFile: sf, classify }) {
  const isInternal = (f) => classify(f) === "internal";
  const out = {
    path: sf.fileName,
    parseErrors: program.getSyntacticDiagnostics(sf).length,
    identifiers: 0, resolved: 0, unresolved: 0,
    symbols: new Map(), refs: [], calls: [], imports: [],
  };
  const line = (pos) => sf.getLineAndCharacterOfPosition(pos).line + 1;

  const symbolRow = (key, sym, kindOverride) => {
    const id = `${key.file}\0${key.start}`;
    if (!out.symbols.has(id)) {
      out.symbols.set(id, { ...key, kind: kindOverride ?? (sym ? symbolKind(sym.flags) : "anonymous"), exported: sym ? isExported(sym) : false, external: !isInternal(key.file) });
    }
    return key;
  };

  const keyOfSymbol = (sym) => {
    const decl = canonicalDeclaration(sym, isInternal);
    if (!decl) return undefined;
    return symbolRow(declarationKey(decl), sym);
  };

  // Key of a function-like node through its symbol, so that calls and identifier references share one row.
  const keyOfFunction = (fn) => {
    const name = functionNameNode(fn);
    if (name) {
      const sym = checker.getSymbolAtLocation(name);
      if (sym?.declarations?.length) return keyOfSymbol(sym);
      const sff = fn.getSourceFile();
      const start = name.getStart(sff);
      return symbolRow({ file: sff.fileName, start, line: sff.getLineAndCharacterOfPosition(start).line + 1, name: name.getText(sff) }, undefined, "function");
    }
    const sff = fn.getSourceFile();
    const start = fn.getStart(sff);
    return symbolRow({ file: sff.fileName, start, line: sff.getLineAndCharacterOfPosition(start).line + 1, name: "<anonymous>" }, undefined, "anonymous-function");
  };

  const handleIdentifier = (node) => {
    const parent = node.parent;
    if (!parent) return;
    if ((ts.isLabeledStatement(parent) || ts.isBreakStatement(parent) || ts.isContinueStatement(parent)) && parent.label === node) return;
    if (SPECIAL.has(node.text)) return;
    out.identifiers++;
    const start = node.getStart(sf);
    let sym = checker.getSymbolAtLocation(node);
    if (sym && ts.isShorthandPropertyAssignment(parent) && parent.name === node) sym = checker.getShorthandAssignmentValueSymbol(parent) ?? sym;
    if (sym && sym.flags & ts.SymbolFlags.Alias) {
      const target = checker.getAliasedSymbol(sym);
      if (target?.declarations?.length) sym = target;
    }
    if (!sym?.declarations?.length) {
      out.unresolved++;
      out.refs.push({ start, line: line(start), name: node.text, kind: "unresolved" });
      return;
    }
    const key = keyOfSymbol(sym);
    const isDef = key.file === sf.fileName && key.start === start;
    const isDecl = !isDef && sym.declarations.some((d) => d.getSourceFile() === sf && (ts.getNameOfDeclaration(d) ?? d).getStart(sf) === start);
    const isWrite = (ts.isBinaryExpression(parent) && parent.left === node && parent.operatorToken.kind >= ts.SyntaxKind.FirstAssignment && parent.operatorToken.kind <= ts.SyntaxKind.LastAssignment)
      || ((ts.isPrefixUnaryExpression(parent) || ts.isPostfixUnaryExpression(parent)) && (parent.operator === ts.SyntaxKind.PlusPlusToken || parent.operator === ts.SyntaxKind.MinusMinusToken));
    out.resolved++;
    out.refs.push({ start, line: line(start), name: node.text, kind: isDef ? "def" : isDecl ? "decl" : isWrite ? "write" : "ref", symbol: key, crossFile: key.file !== sf.fileName });
  };

  const handleCall = (node) => {
    const start = node.getStart(sf);
    const callerNode = enclosingFunction(node);
    const caller = callerNode ? keyOfFunction(callerNode) : undefined;
    let decl;
    try { decl = checker.getResolvedSignature(node)?.declaration; } catch { decl = undefined; }
    if (!decl || ts.isJSDocSignature(decl)) {
      // implicit constructors and untyped callees have no signature declaration: attribute the call to the callee expression's own declaration
      let sym = ts.isPropertyAccessExpression(node.expression) ? checker.getSymbolAtLocation(node.expression.name) : checker.getSymbolAtLocation(node.expression);
      if (sym && sym.flags & ts.SymbolFlags.Alias) { const t = checker.getAliasedSymbol(sym); if (t?.declarations?.length) sym = t; }
      const callee = sym?.declarations?.length ? keyOfSymbol(sym) : undefined;
      out.calls.push({ start, line: line(start), caller, callee, viaExpression: !!callee });
      return;
    }
    let callee;
    if (FUNCTION_LIKE.has(decl.kind)) callee = keyOfFunction(decl);
    else {
      // call/construct signatures, method signatures, property signatures with function types: attribute to the nearest named owner
      let owner = decl;
      while (owner && !ts.getNameOfDeclaration(owner)) owner = owner.parent;
      if (owner && !ts.isSourceFile(owner)) {
        const sym = checker.getSymbolAtLocation(ts.getNameOfDeclaration(owner));
        callee = sym?.declarations?.length ? keyOfSymbol(sym) : symbolRow(declarationKey(owner), undefined, "signature");
      }
    }
    out.calls.push({ start, line: line(start), caller, callee });
  };

  const handleImport = (specNode, { typeOnly, dynamic }) => {
    const spec = specNode.text;
    let mode;
    try { mode = ts.getModeForUsageLocation(sf, specNode, program.getCompilerOptions()); } catch { mode = undefined; }
    const r = program.getResolvedModule(sf, spec, mode)?.resolvedModule;
    // Under project references the resolver reports the referenced project's output (.d.ts); the program maps it to the source file.
    const resolved = r ? (program.getSourceFile(r.resolvedFileName)?.fileName ?? r.resolvedFileName) : undefined;
    // Ambient module declarations (`declare module "node:fs"`) are not file resolutions but are still resolved by the checker.
    let ambient = false;
    if (!r) { let ms; try { ms = checker.getSymbolAtLocation(specNode); } catch { ms = undefined; } ambient = !!(ms && ms.flags & ts.SymbolFlags.ValueModule && ms.declarations?.length); }
    out.imports.push({
      start: specNode.getStart(sf), line: line(specNode.getStart(sf)), specifier: spec,
      resolved,
      external: resolved ? !isInternal(resolved) : ambient ? true : undefined,
      ambient,
      viaNodeModules: r ? !!r.isExternalLibraryImport : undefined,
      typeOnly, dynamic,
    });
  };

  const visit = (node) => {
    switch (node.kind) {
      case ts.SyntaxKind.Identifier:
      case ts.SyntaxKind.PrivateIdentifier:
        handleIdentifier(node);
        return;
      case ts.SyntaxKind.CallExpression: {
        const arg = node.arguments[0];
        if (node.expression.kind === ts.SyntaxKind.ImportKeyword && arg && ts.isStringLiteralLike(arg)) handleImport(arg, { typeOnly: false, dynamic: true });
        else if (ts.isIdentifier(node.expression) && node.expression.text === "require" && arg && ts.isStringLiteralLike(arg)) handleImport(arg, { typeOnly: false, dynamic: true });
        handleCall(node);
        break;
      }
      case ts.SyntaxKind.NewExpression:
        handleCall(node);
        break;
      case ts.SyntaxKind.ImportDeclaration:
        if (ts.isStringLiteralLike(node.moduleSpecifier)) handleImport(node.moduleSpecifier, { typeOnly: !!node.importClause?.isTypeOnly, dynamic: false });
        break;
      case ts.SyntaxKind.ExportDeclaration:
        if (node.moduleSpecifier && ts.isStringLiteralLike(node.moduleSpecifier)) handleImport(node.moduleSpecifier, { typeOnly: !!node.isTypeOnly, dynamic: false });
        break;
      case ts.SyntaxKind.ImportEqualsDeclaration:
        if (ts.isExternalModuleReference(node.moduleReference) && ts.isStringLiteralLike(node.moduleReference.expression)) handleImport(node.moduleReference.expression, { typeOnly: !!node.isTypeOnly, dynamic: false });
        break;
    }
    ts.forEachChild(node, visit);
  };
  visit(sf);
  return out;
}
