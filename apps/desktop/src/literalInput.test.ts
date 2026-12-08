// 字面量输入必须原样交给宿主（见 literalInput.ts）。面板是 TSX，node --test 无法直接渲染，
// 这里按源码核对每个文本输入：除列明的自然语言输入外，都要展开 LITERAL 或关闭 spellcheck。
import { strict as assert } from 'node:assert';
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { LITERAL } from './literalInput.ts';

const hereDir = path.dirname(fileURLToPath(import.meta.url));

type PanelFile = { name: string; source: string };
type TextFieldEntry = { name: string; field: string };

function collectPanels(rootDir: string, prefix = ''): PanelFile[] {
  const dir = prefix ? path.join(rootDir, prefix) : rootDir;
  const out: PanelFile[] = [];
  for (const entry of readdirSync(dir, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name))) {
    const rel = prefix ? `${prefix}/${entry.name}` : entry.name;
    if (entry.isDirectory()) {
      out.push(...collectPanels(rootDir, rel));
    } else if (entry.isFile() && entry.name.endsWith('.tsx')) {
      out.push({ name: rel, source: readFileSync(path.join(rootDir, rel), 'utf8') });
    }
  }
  return out;
}

function findTextFields(panels: PanelFile[]): TextFieldEntry[] {
  return panels.flatMap(({ name, source }) =>
    [...source.matchAll(/<(?:input|textarea)\b[\s\S]*?\/>/g)]
      .map((match) => ({ name, field: match[0] }))
      .filter(({ field }) => !/type="(?:checkbox|radio)"/.test(field)),
  );
}

function expectedLiteralImportSpecifier(relativeFile: string): string {
  const rel = path.posix.relative(path.posix.dirname(relativeFile), 'literalInput.ts');
  return rel.startsWith('.') ? rel : `./${rel}`;
}

function importsSharedLiteral(relativeFile: string, source: string): boolean {
  const escaped = expectedLiteralImportSpecifier(relativeFile).replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  return new RegExp(`import\\s*\\{[^}]*\\bLITERAL\\b[^}]*\\}\\s*from\\s*['"]${escaped}['"]`).test(source);
}

function auditLiteralInputs(rootDir: string, prose: readonly (readonly [string, string])[] = []) {
  const panels = collectPanels(rootDir);
  const textFields = findTextFields(panels);
  const isProse = ({ name, field }: TextFieldEntry) =>
    prose.some(([file, mark]) => file === name && field.includes(mark));
  const unprotected = textFields
    .filter((f) => !isProse(f))
    .filter(({ field }) => !field.includes('{...LITERAL}') && !field.includes('spellCheck={false}'))
    .map(({ name, field }) => `${name}: ${/aria-label=(\S+)/.exec(field)?.[1] ?? field}`);
  const wrongImports = panels
    .filter(({ source }) => source.includes('{...LITERAL}'))
    .filter(({ name, source }) => !importsSharedLiteral(name, source))
    .map(({ name }) => name);
  return { panels, textFields, unprotected, wrongImports };
}

/** 自然语言输入：保留系统的拼写与替换。按文件和标签中一段独有文字认出。 */
const PROSE = [
  ['chat/ChatComposer.tsx', 'placeholder={placeholderState.placeholder}'],
  ['VerificationPanel.tsx', '调整理由'],
  // biome-ignore lint/suspicious/noTemplateCurlyInString: asserts literal source-code pattern in VerificationPanel.tsx
  ['VerificationPanel.tsx', '${label}：${hint}'],
  ['RecoveryPanel.tsx', 'value={note}'],
] as const;

test('LITERAL turns WebKit text checking off, which is what stops `--` becoming an em dash', () => {
  assert.deepEqual(LITERAL, { autoCapitalize: 'off', autoCorrect: 'off', spellCheck: false });
});

test('every literal text field (command, path, name, pattern) opts out of macOS text substitution; only prose keeps it', () => {
  const { textFields, unprotected, wrongImports } = auditLiteralInputs(hereDir, PROSE);
  for (const [file, mark] of PROSE) {
    assert.equal(
      textFields.filter((f) => f.name === file && f.field.includes(mark)).length,
      1,
      `${file} 找不到自然语言输入 ${mark}`,
    );
  }
  assert.deepEqual(unprotected, [], '这些字面量输入未关闭 spellcheck，WebKit 会把 -- 替换成破折号');
  assert.deepEqual(wrongImports, [], '使用 LITERAL 的组件必须引用共享的 apps/desktop/src/literalInput.ts');
});

test('recursive literal input scan detects missing LITERAL and wrong relative imports in subdirectories', () => {
  const dir = mkdtempSync(path.join(tmpdir(), 'durio-literal-scan-'));
  try {
    mkdirSync(path.join(dir, 'ui', 'nested'), { recursive: true });
    writeFileSync(
      path.join(dir, 'ui', 'Missing.tsx'),
      'export const A = () => <input type="text" aria-label="裸输入" />;\n',
    );
    writeFileSync(
      path.join(dir, 'ui', 'WrongImport.tsx'),
      "import { LITERAL } from './literalInput.ts';\nexport const B = () => <input {...LITERAL} />;\n",
    );
    writeFileSync(
      path.join(dir, 'ui', 'nested', 'Valid.tsx'),
      "import { LITERAL } from '../../literalInput.ts';\nexport const C = () => <input {...LITERAL} />;\n",
    );
    const result = auditLiteralInputs(dir);
    assert.deepEqual(result.unprotected, ['ui/Missing.tsx: "裸输入"']);
    assert.deepEqual(result.wrongImports, ['ui/WrongImport.tsx']);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
