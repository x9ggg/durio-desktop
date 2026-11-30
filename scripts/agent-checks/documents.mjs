import fs from 'node:fs/promises';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import * as prettier from 'prettier';

// Node defaults execFileSync maxBuffer to 1 MiB, which overflows on large multi-file commits.
export const GIT_MAX_BUFFER = 64 * 1024 * 1024;

export function gitFiles(root, args) {
  return execFileSync('git', args, { cwd: root, encoding: 'utf8', maxBuffer: GIT_MAX_BUFFER })
    .split('\0')
    .filter(Boolean);
}

export function maintainedMarkdown(file) {
  if (!file.endsWith('.md')) return false;
  if (!file.includes('/') || file.startsWith('docs/')) return true;
  return /^\.scratch\/[^/]+\/(?:README\.md|SYNC\.md|map\.md|issues\/[^/]+\.md)$/.test(file);
}

export function changedFiles(root, staged = false) {
  const stagedFiles = gitFiles(root, ['diff', '--cached', '--name-only', '--diff-filter=ACMR', '-z']);
  if (staged) return stagedFiles;
  return [
    ...new Set([
      ...stagedFiles,
      ...gitFiles(root, ['diff', '--name-only', '--diff-filter=ACMR', '-z']),
      ...gitFiles(root, ['ls-files', '--others', '--exclude-standard', '-z']),
    ]),
  ];
}

function assertStagedFormattingInputs(root, documents) {
  const pending = [
    ...gitFiles(root, ['diff', '--name-only', '-z']),
    ...gitFiles(root, ['ls-files', '--others', '--exclude-standard', '-z']),
  ];
  const drift = pending.filter((file) => {
    if (['pnpm-lock.yaml', 'package-lock.json', 'yarn.lock', '.npmrc'].includes(file)) return true;
    if (!/^(?:\.prettierrc(?:\..*)?|prettier\.config\..*|\.editorconfig|package\.json)$/.test(path.basename(file)))
      return false;
    const directory = path.dirname(file);
    return directory === '.' || documents.some((doc) => doc.startsWith(`${directory}/`));
  });
  if (drift.length) throw new Error(`staged Markdown has unstaged formatting configuration: ${drift.join(', ')}`);
}

function assertSelfContainedConfig(config, source) {
  const refusal = 'staged Markdown requires self-contained JSON formatting configuration (no imports or plugins)';
  if (!['.prettierrc', '.prettierrc.json', 'package.json'].includes(path.basename(config))) throw new Error(refusal);
  let options;
  try {
    options = JSON.parse(source);
  } catch {
    throw new Error(refusal);
  }
  if (path.basename(config) === 'package.json') options = options.prettier;
  const hasPlugins = (value) =>
    value && typeof value === 'object' && (Object.hasOwn(value, 'plugins') || Object.values(value).some(hasPlugins));
  if (!options || typeof options !== 'object' || Array.isArray(options) || hasPlugins(options))
    throw new Error(refusal);
}

async function formattingOptions(root, file, staged) {
  const absolute = path.resolve(root, file);
  const config = await prettier.resolveConfigFile(absolute);
  if (staged && config) {
    const relative = path.relative(root, config);
    if (relative.startsWith('..') || path.isAbsolute(relative) || (await fs.realpath(config)) !== config)
      throw new Error('staged Markdown requires repository-owned formatting configuration');
    let indexed;
    try {
      indexed = execFileSync('git', ['show', `:${relative}`], {
        cwd: root,
        encoding: 'utf8',
        maxBuffer: GIT_MAX_BUFFER,
        stdio: ['ignore', 'pipe', 'ignore'],
      });
    } catch {
      throw new Error(`formatting configuration is not staged: ${relative}`);
    }
    if (indexed !== (await fs.readFile(config, 'utf8')))
      throw new Error(`formatting configuration differs from index: ${relative}`);
    assertSelfContainedConfig(config, indexed);
  }
  if (staged && !config) return { filepath: absolute };
  return { ...(await prettier.resolveConfig(absolute, { config, useCache: false })), filepath: absolute };
}

export async function checkDocuments({ root, files, staged = false, write = false }) {
  if (staged && write) throw new Error('staged documents are read-only');
  root = await fs.realpath(root);
  const selected = (files ?? changedFiles(root, staged)).map((file) => {
    const relative = path.relative(root, path.resolve(root, file));
    if (relative === '..' || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative))
      throw new Error('document escapes repository');
    return relative.split(path.sep).join('/');
  });
  const candidates = [...new Set(selected.filter(maintainedMarkdown))].sort();
  const excluded = selected.filter((file) => file.endsWith('.md') && !maintainedMarkdown(file));
  if (files && !candidates.length) throw new Error('no maintained Markdown selected; archived evidence is excluded');
  if (staged && candidates.length) assertStagedFormattingInputs(root, candidates);
  const checked = [];
  const failed = [];
  for (const file of candidates) {
    const absolute = path.resolve(root, file);
    const relative = path.relative(root, absolute);
    if (relative === '..' || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative))
      throw new Error('document escapes repository');
    if (!staged && (await fs.realpath(absolute)) !== absolute) throw new Error(`document traverses a symlink: ${file}`);
    const source = staged
      ? execFileSync('git', ['show', `:${file}`], { cwd: root, encoding: 'utf8', maxBuffer: GIT_MAX_BUFFER })
      : await fs.readFile(absolute, 'utf8');
    const options = await formattingOptions(root, file, staged);
    // The API checks this explicit maintained file; .prettierignore still protects original archives.
    const formatted = await prettier.format(source, options);
    checked.push(file);
    if (source !== formatted) {
      if (write) await fs.writeFile(absolute, formatted);
      else failed.push(file);
    }
  }
  return { status: failed.length ? 'FAIL' : checked.length ? 'PASS' : 'SKIP', checked, failed, excluded };
}

async function main() {
  const args = process.argv.slice(2);
  const flags = new Set(args.filter((arg) => arg.startsWith('--')));
  if ([...flags].some((flag) => !['--staged', '--write'].includes(flag)))
    throw new Error('usage: documents.mjs [--staged | --write] [maintained.md ...]');
  const files = args.filter((arg) => !arg.startsWith('--'));
  const result = await checkDocuments({
    root: process.cwd(),
    files: files.length ? files : undefined,
    staged: flags.has('--staged'),
    write: flags.has('--write'),
  });
  console.log(JSON.stringify(result));
  if (result.status === 'FAIL') process.exitCode = 1;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error.message);
    process.exitCode = 1;
  });
}
