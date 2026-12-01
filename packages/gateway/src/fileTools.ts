// Pi 的文件工具经宿主执行（票 61、票 25「控制侧 Provider 的文件工具也在边界内执行」）。
// - read／write／edit／ls 用 Pi 自己的工具定义（参数、截断、编辑匹配与结果文字都是 Pi 的），只把文件动作经各自的
//   Operations 一步一步交给宿主（`fileOpRequested`）；Gateway 不读写项目文件。
// - grep／find 整体换成宿主工具：Pi 1.4.0 的 grep 无条件调用本地 rg 且会下载，find 未给 glob 时调用本地 fd。
// - 同一 ToolCall 的步骤依次编号，前一步有回复后才发下一步；最后一步标为 `last`，宿主据此结束该 ToolCall。
//   edit 先读（不是最后一步）再写；Pi 在写之前放弃时补发 `abandon` 结束它，Pi 进入下一步之前宿主已记下结局。
// - read 不用 Pi 的执行：Pi 1.4.0 的 read 解析 macOS 文件名变体时会在 Gateway 进程里探测路径是否存在并改用磁盘上的
//   变体，Workspace 之外也一样，模型可经宿主的答复得知那里有什么（票 08 范围边界）。这里按 Pi 的规则（`@` 前缀、
//   Unicode 空格、`~`、`file://`）只在字符串上解析路径，原样交给宿主，再按 Pi 的规则分行、截断与提示续读。
import { homedir } from 'node:os';
import { basename, dirname, join, resolve as resolvePath } from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  DEFAULT_MAX_BYTES,
  createEditToolDefinition,
  createFindToolDefinition,
  createGrepToolDefinition,
  createLsToolDefinition,
  createReadToolDefinition,
  createWriteToolDefinition,
  defineTool,
  formatSize,
  truncateHead,
  truncateLine,
  type AgentToolResult,
  type EditOperations,
  type LsOperations,
  type TruncationResult,
  type ToolDefinition,
  type WriteOperations,
} from '@earendil-works/pi-coding-agent';
import type { FileOp, FileTool, InjectedRule, RuleInjection } from '@durio/protocol';
import { askHost, fetched, modelCallId, type HostLink } from './hostCall.ts';

function escapeRuleAttr(value: string): string {
  return value.replaceAll('&', '&amp;').replaceAll('"', '&quot;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');
}

function escapeRuleTags(content: string): string {
  return content.replace(/<(\/?\s*(?:durio-rule|project_instructions))(?![a-z0-9_-])/gi, '&lt;$1');
}

/** 将宿主经独立结构化通道返回的规则包装为转义定界的 `<durio-rule>` 独立内容块（票 156）。 */
export function formatRuleBlock(rule: Pick<InjectedRule, 'path' | 'content'>): string {
  return `<durio-rule path="${escapeRuleAttr(rule.path)}">\n${escapeRuleTags(rule.content)}\n</durio-rule>`;
}

const GREP_LIMIT = 100;
const FIND_LIMIT = 1000;
/** 宿主协议里的 u32 上限；在边界校验，避免非法数值打断控制通道。 */
const U32_MAX = 0xffff_ffff;
/** 与 Pi 的 grep 相同的单行上限（字符）。 */
const LINE_LIMIT = 500;

/** 一个文件工具 ToolCall 交给宿主的步骤。 */
class HostSteps {
  private next = 0;
  /** 已有回复的最后一步不是 `last`：宿主那边的 ToolCall 还没有结束。 */
  private open = false;
  private inflight: Promise<unknown> = Promise.resolve();
  /** 宿主在最终成功文件步骤附带的待交付规则批次（票 156）；与原始文件字节严格分离。 */
  private pendingRuleInjection: RuleInjection | undefined;
  private rulesSettled = false;
  private readonly link: HostLink;
  private readonly callId: string;
  private readonly tool: FileTool;
  private readonly signal: AbortSignal | undefined;

  constructor(link: HostLink, callId: string, tool: FileTool, signal: AbortSignal | undefined) {
    this.link = link;
    this.callId = callId;
    this.tool = tool;
    this.signal = signal;
  }

  /** 交出一步并等宿主的结果：退出码 0 时为取回的内容，否则抛出宿主给出的原因。 */
  async run(op: FileOp, last: boolean): Promise<Buffer> {
    const { exitCode, bytes } = await this.exited(op, last);
    if (exitCode !== 0) throw new Error(bytes.toString('utf8').trim() || `exit code ${exitCode}`);
    return bytes;
  }

  /** 交出一步，返回宿主给出的退出码与取回的内容；宿主没有执行时抛出它给出的原因。 */
  async exited(op: FileOp, last: boolean): Promise<{ exitCode: number; bytes: Buffer }> {
    if (this.signal?.aborted) throw new Error('Operation aborted');
    const answer = this.ask(op, last, this.signal);
    this.inflight = answer.catch(() => {});
    const { result, stopped } = await answer;
    this.open = !last;
    if (result.kind === 'failed') throw new Error(result.detail);
    if (last && result.exitCode === 0 && result.ruleInjection !== undefined) {
      this.pendingRuleInjection = result.ruleInjection;
    }
    if (stopped) throw new Error(stopped);
    if (this.signal?.aborted) throw new Error('Operation aborted');
    const bytes = await fetched(this.callId, result.output, this.link.outputs);
    if (this.signal?.aborted) throw new Error('Operation aborted');
    return { exitCode: result.exitCode, bytes };
  }

  /** 正常分页、截断或结果消息构造完成形成最终 `AgentToolResult` 后，附加独立 `<durio-rule>` 块并回报宿主已交付（票 156）。 */
  deliverRules(result: AgentToolResult<unknown>): AgentToolResult<unknown> {
    const injection = this.pendingRuleInjection;
    if (!injection || this.rulesSettled) return result;
    if (this.signal?.aborted) throw new Error('Operation aborted');
    const blocks = injection.rules.map((rule) => ({
      type: 'text' as const,
      text: formatRuleBlock(rule),
    }));
    const withRules: AgentToolResult<unknown> =
      blocks.length > 0 ? { ...result, content: [...result.content, ...blocks] } : result;
    this.rulesSettled = true;
    this.link.events.emit({ type: 'ruleInjectionSettled', callId: this.callId, delivered: true });
    return withRules;
  }

  /** 工具步骤抛错（如 `read` offset 越界、输出读取失败或中止）时释放宿主侧规则预留（票 156）。 */
  releaseRules() {
    if (!this.pendingRuleInjection || this.rulesSettled) return;
    this.rulesSettled = true;
    this.link.events.emit({ type: 'ruleInjectionSettled', callId: this.callId, delivered: false });
  }

  /** Pi 的工具结束（成功、失败或中止）之后：等在途的一步有回复；宿主的 ToolCall 仍未结束时以 `abandon` 结束它。 */
  async end(detail: string) {
    await this.inflight;
    if (!this.open) return;
    await this.ask({ kind: 'abandon', detail }, true, undefined).catch(() => {});
  }

  private ask(op: FileOp, last: boolean, signal: AbortSignal | undefined) {
    const step = this.next++;
    return askHost(
      this.link,
      this.callId,
      {
        type: 'fileOpRequested',
        callId: this.callId,
        modelCallId: modelCallId(this.callId),
        tool: this.tool,
        step,
        last,
        op,
      },
      { signal },
    );
  }
}

type AnyTool = ToolDefinition;
type ExecuteArgs = Parameters<AnyTool['execute']>;
/** 交给模型的外形取自 Pi 的工具定义（名称、说明、参数与参数整理）；终端渲染不需要。 */
type Shape = Pick<AnyTool, 'name' | 'label' | 'description' | 'promptSnippet' | 'promptGuidelines'> & {
  parameters: AnyTool['parameters'];
  prepareArguments?: (args: unknown) => unknown;
};

/**
 * 以 Pi 工具定义的外形，每次调用用该调用的步骤（[`HostSteps`]）构造执行。Pi 的工具结束之后才交回结果：此时宿主已
 * 记下该 ToolCall 的结局。
 */
function hosted(
  { name, label, description, promptSnippet, promptGuidelines, parameters, prepareArguments }: Shape,
  tool: FileTool,
  link: HostLink,
  run: (steps: HostSteps, args: ExecuteArgs) => Promise<AgentToolResult<unknown>>,
): AnyTool {
  return defineTool({
    name,
    label,
    description,
    promptSnippet,
    promptGuidelines,
    parameters,
    prepareArguments,
    execute: async (...args: ExecuteArgs) => {
      const [toolCallId, , signal] = args;
      const steps = new HostSteps(link, toolCallId, tool, signal);
      let reason = 'Pi 没有写入就结束了这次调用';
      try {
        const result = await run(steps, args);
        return steps.deliverRules(result);
      } catch (error) {
        steps.releaseRules();
        reason = error instanceof Error ? error.message : String(error);
        throw error;
      } finally {
        await steps.end(reason);
      }
    },
  });
}

/** 与 Pi 的 `resolveToCwd` 相同的字符串解析：去掉 `@` 前缀、Unicode 空格换成空格、展开 `~` 与 `file://`；不访问文件系统。 */
export function resolveLikePi(path: string, cwd: string): string {
  let normalized = path.replace(UNICODE_SPACES, ' ');
  if (normalized.startsWith('@')) normalized = normalized.slice(1);
  if (normalized === '~') return homedir();
  if (normalized.startsWith('~/')) normalized = join(homedir(), normalized.slice(2));
  if (normalized.startsWith('file://')) normalized = fileURLToPath(normalized);
  return resolvePath(cwd, normalized);
}

const UNICODE_SPACES = /[\u00A0\u2000-\u200A\u202F\u205F\u3000]/g;

type ReadInput = { path: string; offset?: number; limit?: number };

/** read：一步读出全部内容（宿主执行），再按 Pi 1.4.0 read 的文本规则给出。 */
async function read(steps: HostSteps, input: ReadInput, cwd: string) {
  const bytes = await steps.run({ kind: 'read', path: resolveLikePi(input.path, cwd) }, true);
  return text(readView(bytes.toString('utf8'), input));
}

/** 与 Pi 1.4.0 read 的文本分支相同：`offset`（从 1 起）与 `limit` 选行，按行数与字节上限截断并提示怎样续读。 */
export function readView(content: string, { path, offset, limit }: ReadInput): string {
  const lines = content.split('\n');
  const start = offset ? Math.max(0, offset - 1) : 0;
  if (start >= lines.length) throw new Error(`Offset ${offset} is beyond end of file (${lines.length} lines total)`);
  const end = limit === undefined ? lines.length : Math.min(start + limit, lines.length);
  const truncation = truncateHead(lines.slice(start, end).join('\n'));
  const first = start + 1;
  if (truncation.firstLineExceedsLimit) {
    const size = formatSize(Buffer.byteLength(lines[start]!, 'utf-8'));
    return `[Line ${first} is ${size}, exceeds ${formatSize(DEFAULT_MAX_BYTES)} limit. Use bash: sed -n '${first}p' ${path} | head -c ${DEFAULT_MAX_BYTES}]`;
  }
  if (truncation.truncated) return `${truncation.content}\n\n[${shown(first, truncation, lines.length)}]`;
  if (end < lines.length) {
    return `${truncation.content}\n\n[${lines.length - end} more lines in file. Use offset=${end + 1} to continue.]`;
  }
  return truncation.content;
}

/** 截断时的续读提示。 */
function shown(first: number, truncation: TruncationResult, total: number): string {
  const last = first + truncation.outputLines - 1;
  const limit = truncation.truncatedBy === 'lines' ? '' : ` (${formatSize(DEFAULT_MAX_BYTES)} limit)`;
  return `Showing lines ${first}-${last} of ${total}${limit}. Use offset=${last + 1} to continue.`;
}

/** edit：先读（不是最后一步），Pi 算出替换后的全文再写回（最后一步，宿主核对文件仍是读到的内容）。 */
function editOps(steps: HostSteps): EditOperations {
  let content: Buffer | undefined;
  return {
    access: async (path) => {
      content = await steps.run({ kind: 'read', path }, false);
    },
    readFile: async () => content!,
    writeFile: async (path, text) => void (await steps.run({ kind: 'write', path, content: text }, true)),
  };
}

/** write：父目录由宿主在写入时一并创建，只有一步。 */
function writeOps(steps: HostSteps): WriteOperations {
  return {
    mkdir: async () => {},
    writeFile: async (path, content) => void (await steps.run({ kind: 'write', path, content }, true)),
  };
}

/** ls：一步列出目录（目录名以 `/` 结尾）；Pi 之后对各项的 stat 按这次列出的结果回答。 */
function lsOps(steps: HostSteps): LsOperations {
  let dir = '';
  const folders = new Set<string>();
  let names: string[] = [];
  return {
    exists: async (path) => {
      dir = path;
      const listed = (await steps.run({ kind: 'list', path }, true)).toString('utf8');
      names = listed
        .split('\n')
        .filter(Boolean)
        .map((line) => {
          if (!line.endsWith('/')) return line;
          folders.add(line.slice(0, -1));
          return line.slice(0, -1);
        });
      return true;
    },
    stat: async (path) => ({
      isDirectory: () => path === dir || (dirname(path) === dir && folders.has(basename(path))),
    }),
    readdir: async () => names,
  };
}

const text = (body: string): AgentToolResult<unknown> => ({
  content: [{ type: 'text', text: body }],
  details: undefined,
});

/** 宿主给出的行：每行按 Pi 的单行上限、整体按字节上限截断；行数到达上限时提示加大 `limit`。 */
function limited(output: string, limit: number, what: string): AgentToolResult<unknown> {
  const lines = output.split('\n').filter(Boolean);
  const shortened = lines.map((line) => truncateLine(line, LINE_LIMIT).text);
  const truncation = truncateHead(shortened.join('\n'), { maxLines: Number.MAX_SAFE_INTEGER });
  const notices = [];
  if (lines.length >= limit) notices.push(`${limit} ${what} limit reached. Use limit=${limit * 2} for more`);
  if (truncation.truncated) notices.push(`${formatSize(DEFAULT_MAX_BYTES)} limit reached`);
  return text(notices.length ? `${truncation.content}\n\n[${notices.join('. ')}]` : truncation.content);
}

type GrepInput = {
  pattern: string;
  path?: string;
  glob?: string;
  ignoreCase?: boolean;
  literal?: boolean;
  context?: number;
  limit?: number;
};
type FindInput = { pattern: string; path?: string; limit?: number };

/** grep 由宿主在边界内执行（不调用 rg）：没有匹配是退出码 1。 */
async function grep(steps: HostSteps, input: GrepInput, resolve: (path: string | undefined) => string) {
  const op = grepOp(input, resolve(input.path));
  const { exitCode, bytes } = await steps.exited(op, true);
  const output = bytes.toString('utf8');
  if (exitCode === 1) return text('No matches found');
  if (exitCode !== 0) throw new Error(output.trim() || `grep exited with code ${exitCode}`);
  return limited(output, op.limit, 'matches');
}

/** 在边界校验协议里的 u32 参数（有限整数且落在闭区间 `[min, U32_MAX]`），非法值直接拒绝而不发往宿主。 */
function parseU32(value: unknown, fallback: number, name: string, min: number): number {
  if (value === undefined) return fallback;
  if (typeof value !== 'number' || !Number.isInteger(value) || value < min || value > U32_MAX) {
    throw new Error(`invalid ${name}: expected integer between ${min} and ${U32_MAX}`);
  }
  return value === 0 ? 0 : value;
}

/** grep 的参数在边界校验并补上 Pi 的默认值：空 glob 即不过滤，`context` 为 0..=u32::MAX，`limit` 为 1..=u32::MAX。 */
function grepOp(input: GrepInput, path: string): Extract<FileOp, { kind: 'grep' }> {
  if (typeof input.pattern !== 'string') throw new Error('invalid pattern: expected string');
  if (input.glob !== undefined && typeof input.glob !== 'string') throw new Error('invalid glob: expected string');
  return {
    kind: 'grep',
    pattern: input.pattern,
    path,
    glob: input.glob || null,
    ignoreCase: input.ignoreCase === true,
    literal: input.literal === true,
    context: parseU32(input.context, 0, 'context', 0),
    limit: parseU32(input.limit, GREP_LIMIT, 'limit', 1),
  };
}

/** find 由宿主在边界内执行（不调用 fd）。 */
async function find(steps: HostSteps, input: FindInput, resolve: (path: string | undefined) => string) {
  if (typeof input.pattern !== 'string') throw new Error('invalid pattern: expected string');
  const limit = parseU32(input.limit, FIND_LIMIT, 'limit', 1);
  const found = (
    await steps.run({ kind: 'find', pattern: input.pattern, path: resolve(input.path), limit }, true)
  ).toString('utf8');
  return found.trim() ? limited(found, limit, 'results') : text('No files found matching pattern');
}

/**
 * 本 Run 交给宿主执行的文件工具。`cwd` 是 Workspace 根：Pi 按它解析相对路径，交给宿主的是绝对路径。
 * `link` 与 bash 共用本 Run 的事件流、等待表与输出取回。
 */
export function hostFileTools(cwd: string, link: HostLink): AnyTool[] {
  const resolve = (path: string | undefined) => {
    if (path !== undefined && typeof path !== 'string') throw new Error('invalid path: expected string');
    return resolveLikePi(path || '.', cwd);
  };
  const pi =
    <Ops>(
      create: (cwd: string, options?: { operations?: Ops }) => Pick<AnyTool, 'execute'>,
      ops: (s: HostSteps) => Ops,
    ) =>
    (steps: HostSteps, args: ExecuteArgs) =>
      create(cwd, { operations: ops(steps) }).execute(...args);
  const grepShape = createGrepToolDefinition(cwd);
  const findShape = createFindToolDefinition(cwd);
  return [
    hosted(createReadToolDefinition(cwd), 'read', link, (steps, [, input]) => read(steps, input as ReadInput, cwd)),
    hosted(createWriteToolDefinition(cwd), 'write', link, pi(createWriteToolDefinition, writeOps)),
    hosted(createEditToolDefinition(cwd), 'edit', link, pi(createEditToolDefinition, editOps)),
    hosted(createLsToolDefinition(cwd), 'ls', link, pi(createLsToolDefinition, lsOps)),
    hosted({ ...grepShape, description: GREP_DESCRIPTION }, 'grep', link, (steps, [, input]) =>
      grep(steps, input as GrepInput, resolve),
    ),
    hosted({ ...findShape, description: FIND_DESCRIPTION }, 'find', link, (steps, [, input]) =>
      find(steps, input as FindInput, resolve),
    ),
  ];
}

const GREP_DESCRIPTION =
  'Search file contents for a pattern. Returns matching lines as path:line:text. Skips .git and node_modules. ' +
  `Output is limited to \`limit\` lines (default ${GREP_LIMIT}) or ${DEFAULT_MAX_BYTES / 1024}KB.`;
const FIND_DESCRIPTION =
  "Search for files by glob pattern (e.g. '*.ts' or 'src/**/*.spec.ts'). Returns paths relative to the search " +
  `directory. Skips .git and node_modules. Output is limited to \`limit\` results (default ${FIND_LIMIT}).`;
