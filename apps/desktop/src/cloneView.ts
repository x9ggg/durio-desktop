// 系统 `git clone` 克隆仓库对话框的纯展示、推导、校验与状态机（票 159；规格 154 Track E1）。
// 与宿主边界保持同源校验规则，目录拒绝文案复用 workspaceView.ts 的 notOpenedReasonText。
import type {
  CancelCloneOutcome,
  CloneGitReadiness,
  CloneOperationView,
  ClonePlacement,
  CloneProgressEvent,
  CloneRefusal,
  CloneRequest,
  CloneStatus,
  ProjectView,
  RetryCloneRegistrationOutcome,
  StartCloneOutcome,
} from '@durio/protocol';
import type { Tone } from './runView.ts';
import { notOpenedReasonText } from './workspaceView.ts';

export type ClonePlacementMode = 'newProject' | 'addToProject';
export type CloneViewTone = Tone | 'muted';

export type CloneNotice = {
  tone: Tone;
  text: string;
};

export type CloneProgressBuffer = {
  lines: string[];
  overwriteNext: boolean;
};

export type CloneFormErrors = {
  git?: string;
  url?: string;
  parentDir?: string;
  folderName?: string;
  placement?: string;
};

export type CloneFormValidation = { ok: true; request: CloneRequest } | { ok: false; errors: CloneFormErrors };

export type CloneDialogState = {
  gitReadiness: CloneGitReadiness | null | undefined;
  gitReadinessError?: string;
  url: string;
  parentDir: string;
  folderName: string;
  folderNameManual: boolean;
  placementMode: ClonePlacementMode;
  submitting: boolean;
  cancelling: boolean;
  retryingRegistrationId?: string;
  activeOperation: CloneOperationView | null;
  progress: CloneProgressBuffer;
  recentOperations: CloneOperationView[];
  error?: string;
  notice?: CloneNotice;
};

export type CloneDialogAction =
  | { type: 'reset'; defaultPlacement?: ClonePlacementMode; canAddToCurrentProject?: boolean }
  | { type: 'syncProjectAvailability'; canAddToCurrentProject: boolean }
  | { type: 'setGitReadiness'; readiness: CloneGitReadiness }
  | { type: 'failGitReadiness'; error: unknown }
  | { type: 'setRecentOperations'; operations: CloneOperationView[] }
  | { type: 'setUrl'; value: string }
  | { type: 'setParentDir'; value: string }
  | { type: 'setFolderName'; value: string }
  | { type: 'resetAutoFolderName' }
  | { type: 'setPlacementMode'; mode: ClonePlacementMode }
  | { type: 'beginStart' }
  | { type: 'finishStart'; outcome: StartCloneOutcome }
  | { type: 'failStart'; error: unknown }
  | { type: 'receiveProgress'; event: CloneProgressEvent }
  | { type: 'beginCancel' }
  | { type: 'finishCancel'; outcome: CancelCloneOutcome }
  | { type: 'failCancel'; error: unknown }
  | { type: 'beginRetryRegistration'; operationId: string }
  | { type: 'finishRetryRegistration'; outcome: RetryCloneRegistrationOutcome }
  | { type: 'failRetryRegistration'; error: unknown }
  | { type: 'selectRecentOperation'; operation: CloneOperationView }
  | { type: 'clearNotice' };

const DEFAULT_MAX_PROGRESS_LINES = 120;
const MAX_FOLDER_BYTES = 255;

export function emptyProgressBuffer(): CloneProgressBuffer {
  return { lines: [], overwriteNext: false };
}

export function isCloneActiveStatus(status: CloneStatus): boolean {
  return status === 'pending' || status === 'cloning';
}

/** 克隆状态单调推进校验：`pending -> cloning -> published -> registered`，终态绝不回退为在途态或更早阶段。 */
export function canTransitionCloneStatus(current: CloneStatus, incoming: CloneStatus): boolean {
  if (current === incoming) return true;
  switch (current) {
    case 'pending':
      return true;
    case 'cloning':
      return incoming !== 'pending';
    case 'published':
      return incoming === 'registered';
    case 'registered':
    case 'cancelled':
    case 'failed':
    case 'unknown':
      return false;
  }
}

export function isCloneFormLocked(
  state: Pick<CloneDialogState, 'submitting' | 'cancelling' | 'activeOperation'>,
): boolean {
  if (state.submitting || state.cancelling) return true;
  return Boolean(state.activeOperation && isCloneActiveStatus(state.activeOperation.status));
}

export function canAddToProject(project: ProjectView | null | undefined): project is ProjectView {
  return Boolean(project && project.project.archivedAt === null);
}

export function canCloseCloneDialog(state: CloneDialogState): boolean {
  return !isCloneFormLocked(state);
}

/** 构造对话框初始状态：默认打开为新项目，允许显式传入入口预设落位（如项目页「工作目录」）。 */
export function initialCloneDialogState(options?: {
  defaultPlacement?: ClonePlacementMode;
  canAddToCurrentProject?: boolean;
}): CloneDialogState {
  const placementMode: ClonePlacementMode =
    options?.defaultPlacement === 'addToProject' && options?.canAddToCurrentProject ? 'addToProject' : 'newProject';
  return {
    gitReadiness: undefined,
    url: '',
    parentDir: '',
    folderName: '',
    folderNameManual: false,
    placementMode,
    submitting: false,
    cancelling: false,
    activeOperation: null,
    progress: emptyProgressBuffer(),
    recentOperations: [],
  };
}

function hasWhitespaceOrControl(value: string): boolean {
  for (let i = 0; i < value.length; i += 1) {
    const code = value.charCodeAt(i);
    if (code <= 0x20 || code === 0x7f) return true;
  }
  return /\s/.test(value);
}

function hasControlChar(value: string): boolean {
  for (let i = 0; i < value.length; i += 1) {
    const code = value.charCodeAt(i);
    if (code < 0x20 || code === 0x7f) return true;
  }
  return false;
}

function utf8ByteLength(value: string): number {
  return new TextEncoder().encode(value).length;
}

function isValidHostPort(authority: string): boolean {
  if (!authority) return false;
  let host = authority;
  let port: string | undefined;
  if (authority.startsWith('[')) {
    const endBracket = authority.indexOf(']');
    if (endBracket < 0) return false;
    host = authority.slice(1, endBracket);
    const rest = authority.slice(endBracket + 1);
    if (rest.length > 0) {
      if (!rest.startsWith(':')) return false;
      port = rest.slice(1);
    }
  } else {
    const colon = authority.lastIndexOf(':');
    if (colon >= 0) {
      host = authority.slice(0, colon);
      port = authority.slice(colon + 1);
    }
  }
  if (!isValidHostname(host)) return false;
  if (port !== undefined) {
    if (!/^\d+$/.test(port)) return false;
    const numeric = Number(port);
    if (!Number.isInteger(numeric) || numeric < 1 || numeric > 65535) return false;
  }
  return true;
}

function isValidHostname(host: string): boolean {
  if (!host || host.startsWith('-')) return false;
  return /^[A-Za-z0-9._:-]+$/.test(host);
}

function isValidSshUser(user: string): boolean {
  if (!user || user.startsWith('-')) return false;
  return !user.includes('/') && !user.includes('\\') && !user.includes(':');
}

function stripGitSuffix(segment: string): string {
  if (segment.endsWith('.git')) {
    return segment.slice(0, -4);
  }
  return segment;
}

function lastSafePathSegment(rawPath: string, decodePercent: boolean): string {
  const withoutQuery = rawPath.split(/[?#]/, 1)[0] ?? '';
  let trimmed = withoutQuery;
  while (trimmed.endsWith('/')) {
    trimmed = trimmed.slice(0, -1);
  }
  if (!trimmed) return '';
  const lastSlash = trimmed.lastIndexOf('/');
  const rawSegment = lastSlash >= 0 ? trimmed.slice(lastSlash + 1) : trimmed;
  if (!rawSegment) return '';
  let decoded = rawSegment;
  if (decodePercent) {
    try {
      decoded = decodeURIComponent(rawSegment);
    } catch {
      return '';
    }
  }
  const candidate = stripGitSuffix(decoded);
  if (validateCloneFolderNameInput(candidate) !== undefined) return '';
  return candidate;
}

/** 从仓库地址自动推导默认目标文件夹名（URL 最后一段去除 `.git`）；非法或无法推导时返回空串。 */
export function deriveCloneFolderName(rawUrl: string): string {
  const trimmed = rawUrl.trim();
  if (!trimmed || trimmed.startsWith('-') || hasWhitespaceOrControl(trimmed)) return '';

  const schemeIdx = trimmed.indexOf('://');
  if (schemeIdx >= 0) {
    const scheme = trimmed.slice(0, schemeIdx).toLowerCase();
    const rest = trimmed.slice(schemeIdx + 3);
    if (scheme === 'https' || scheme === 'http' || scheme === 'ssh') {
      const pathStart = rest.indexOf('/');
      if (pathStart < 0) return '';
      return lastSafePathSegment(rest.slice(pathStart + 1), false);
    }
    if (scheme === 'file') {
      if (rest.includes('?') || rest.includes('#')) return '';
      let pathPart = '';
      if (rest.startsWith('/')) {
        pathPart = rest;
      } else {
        const slash = rest.indexOf('/');
        if (slash < 0) return '';
        const host = rest.slice(0, slash);
        if (host.toLowerCase() !== 'localhost') return '';
        pathPart = rest.slice(slash);
      }
      return lastSafePathSegment(pathPart, true);
    }
    return '';
  }

  if (trimmed.includes('::') || trimmed.startsWith('/') || trimmed.startsWith('.') || trimmed.startsWith('~')) {
    return '';
  }
  const firstSlash = trimmed.indexOf('/');
  const prefix = firstSlash >= 0 ? trimmed.slice(0, firstSlash) : trimmed;
  const atIdx = trimmed.indexOf('@');
  if (atIdx <= 0 || !prefix.includes('@')) return '';
  const afterAt = trimmed.slice(atIdx + 1);
  const colonIdx = afterAt.indexOf(':');
  if (colonIdx <= 0) return '';
  const pathPart = afterAt.slice(colonIdx + 1);
  if (!pathPart || pathPart.startsWith(':') || pathPart.startsWith('-')) return '';
  return lastSafePathSegment(pathPart, false);
}

/** 校验克隆源 URL（前端即时提示，最终仍以宿主 Rust 边界校验为唯一权威）。 */
export function validateCloneUrlInput(rawUrl: string): string | undefined {
  if (hasControlChar(rawUrl)) return '仓库地址不能包含空白或控制字符。';
  const raw = rawUrl.trim();
  if (!raw) return '请输入仓库地址。';
  if (raw.startsWith('-')) return '仓库地址不能以 `-` 开头。';
  if (hasWhitespaceOrControl(raw)) return '仓库地址不能包含空白或控制字符。';

  const schemeIdx = raw.indexOf('://');
  if (schemeIdx >= 0) {
    const scheme = raw.slice(0, schemeIdx);
    const lower = scheme.toLowerCase();
    const rest = raw.slice(schemeIdx + 3);

    if (lower === 'https' || lower === 'http') {
      const authorityEnd = rest.search(/[/?#]/);
      const authority = authorityEnd >= 0 ? rest.slice(0, authorityEnd) : rest;
      if (authority.includes('@')) {
        return 'HTTP/HTTPS 地址不得内嵌用户名、密码或令牌，请由系统 Git 凭证助手提供认证。';
      }
      if (!isValidHostPort(authority)) return 'HTTP/HTTPS 仓库地址的主机名或端口无效。';
      const tail = authorityEnd >= 0 ? rest.slice(authorityEnd) : '';
      if (!tail.startsWith('/')) return 'HTTP/HTTPS 仓库地址缺少仓库路径。';
      const pathOnly = (tail.slice(1).split(/[?#]/, 1)[0] ?? '').trim();
      if (!pathOnly) return 'HTTP/HTTPS 仓库地址缺少仓库路径。';
      return undefined;
    }

    if (lower === 'ssh') {
      const slash = rest.indexOf('/');
      if (slash < 0) return 'SSH 仓库地址缺少仓库路径。';
      const authority = rest.slice(0, slash);
      const pathPart = rest.slice(slash + 1);
      if (!pathPart || authority.includes('?') || authority.includes('#')) {
        return 'SSH 仓库地址格式无效。';
      }
      const atIdx = authority.indexOf('@');
      let hostPort = authority;
      if (atIdx >= 0) {
        const userinfo = authority.slice(0, atIdx);
        hostPort = authority.slice(atIdx + 1);
        if (hostPort.includes('@')) return 'SSH 仓库地址包含多个 `@`。';
        if (userinfo.includes(':')) {
          return 'SSH 仓库地址不得内嵌口令，请改用本机 SSH 密钥或 ssh-agent。';
        }
        if (!isValidSshUser(userinfo)) return 'SSH 仓库地址用户名无效。';
      }
      if (!isValidHostPort(hostPort)) return 'SSH 仓库地址的主机名或端口无效。';
      return undefined;
    }

    if (lower === 'file') {
      if (rest.includes('?') || rest.includes('#')) {
        return '`file://` 仓库地址不允许包含查询串或片段。';
      }
      let rawPath = '';
      if (rest.startsWith('/')) {
        rawPath = rest;
      } else {
        const slash = rest.indexOf('/');
        if (slash < 0) return '`file://` 仓库地址必须是绝对路径。';
        const host = rest.slice(0, slash);
        if (host && host.toLowerCase() !== 'localhost') {
          return `\`file://\` 仅允许本机路径（空主机或 localhost），拒绝主机 \`${host}\`。`;
        }
        rawPath = rest.slice(slash);
      }
      try {
        const decoded = decodeURIComponent(rawPath);
        if (!decoded.startsWith('/') || hasControlChar(decoded)) {
          return '`file://` 解码后的路径无效。';
        }
      } catch {
        return '`file://` 路径包含无效的百分号编码。';
      }
      return undefined;
    }

    return `不支持的仓库协议 \`${scheme}://\`；仅允许 https://、http://、ssh://、SCP（git@host:path）与 file://。`;
  }

  if (raw.includes('::')) {
    return '不允许使用 Git 远程 helper 语法（`::`）。';
  }
  if (raw.startsWith('/') || raw.startsWith('.') || raw.startsWith('~')) {
    return '不支持裸本地路径，请使用 file://、https://、http://、ssh:// 或 git@host:path 地址。';
  }

  const firstSlash = raw.indexOf('/');
  const prefix = firstSlash >= 0 ? raw.slice(0, firstSlash) : raw;
  const atIdx = raw.indexOf('@');
  if (atIdx < 0) {
    const colon = prefix.indexOf(':');
    if (colon > 0 && /^[A-Za-z0-9+.-]+$/.test(prefix.slice(0, colon))) {
      return `不支持的仓库协议 \`${prefix.slice(0, colon)}:\`；仅允许 https://、http://、ssh://、SCP（git@host:path）与 file://。`;
    }
    return '仓库地址格式无效，请使用 https://、http://、ssh://、git@host:path 或 file:// 地址。';
  }
  if (!prefix.includes('@')) {
    return '不支持裸本地路径，请使用 https://、http://、ssh://、git@host:path 或 file:// 地址。';
  }
  const userinfo = raw.slice(0, atIdx);
  const afterAt = raw.slice(atIdx + 1);
  if (userinfo.includes(':')) {
    return 'SCP 风格 SSH 地址不得内嵌口令，请改用本机 SSH 密钥或 ssh-agent。';
  }
  if (!isValidSshUser(userinfo)) return 'SCP 风格 SSH 地址用户名无效。';
  const colonIdx = afterAt.indexOf(':');
  if (colonIdx < 0) return 'SCP 风格 SSH 地址缺少 `:仓库路径`。';
  const host = afterAt.slice(0, colonIdx);
  const pathPart = afterAt.slice(colonIdx + 1);
  if (host.includes('@') || host.includes('/') || host.includes('\\') || !isValidHostname(host)) {
    return 'SCP 风格 SSH 地址主机名无效。';
  }
  if (!pathPart || pathPart.startsWith(':') || pathPart.startsWith('-')) {
    return 'SCP 风格 SSH 地址的仓库路径无效。';
  }
  return undefined;
}

/** 校验目标文件夹名：单级安全路径分量（预览、校验与提交使用同一空白口径）。 */
export function validateCloneFolderNameInput(name: string): string | undefined {
  if (!name.trim()) return '请输入目标文件夹名。';
  if (name !== name.trim()) return '目标文件夹名首尾不能包含空白字符。';
  if (name === '.' || name === '..') return '目标文件夹名不能为 `.` 或 `..`。';
  if (name.includes('/') || name.includes('\\') || name.includes('\0')) {
    return '目标文件夹名只能是单级目录名，不能包含路径分隔符。';
  }
  if (hasControlChar(name)) return '目标文件夹名不能包含控制字符。';
  if (utf8ByteLength(name) > MAX_FOLDER_BYTES) return '目标文件夹名过长（不能超过 255 字节）。';
  return undefined;
}

/** 计算最终落位目录预览路径（与提交到宿主的 `folderName` 口径一致）。 */
export function computeCloneTargetPath(parentDir: string, folderName: string): string | undefined {
  const parent = parentDir.trim();
  if (!parent || !folderName.trim()) return undefined;
  const normalizedParent = parent === '/' ? '' : parent.replace(/\/+$/, '');
  return `${normalizedParent}/${folderName}`;
}

/** 校验整张克隆表单并组装可直接提交宿主的 `CloneRequest`。 */
export function validateCloneForm(
  state: Pick<CloneDialogState, 'gitReadiness' | 'url' | 'parentDir' | 'folderName' | 'placementMode'>,
  currentProject: ProjectView | null | undefined,
): CloneFormValidation {
  const errors: CloneFormErrors = {};
  if (state.gitReadiness?.state === 'missing') {
    errors.git = state.gitReadiness.detail;
  }
  const urlError = validateCloneUrlInput(state.url);
  if (urlError) errors.url = urlError;

  const parentDir = state.parentDir.trim();
  if (!parentDir) {
    errors.parentDir = '请选择克隆目标父目录。';
  }

  const folderError = validateCloneFolderNameInput(state.folderName);
  if (folderError) errors.folderName = folderError;

  let placement: ClonePlacement = { mode: 'newProject' };
  if (state.placementMode === 'addToProject') {
    if (!canAddToProject(currentProject)) {
      errors.placement = '当前没有可加入的活动项目，请改选「打开为新项目」。';
    } else {
      placement = { mode: 'addToProject', projectId: currentProject.project.id };
    }
  }

  if (Object.keys(errors).length > 0) {
    return { ok: false, errors };
  }
  return {
    ok: true,
    request: {
      url: state.url.trim(),
      parentDir,
      folderName: state.folderName,
      placement,
    },
  };
}

/** 将 `git clone --progress` 的增量 stderr 片段合并到有界行缓冲，正确处理 `\r` 原地覆盖与 `\n` 换行。 */
export function appendCloneProgressChunk(
  buffer: CloneProgressBuffer,
  chunk: string,
  maxLines = DEFAULT_MAX_PROGRESS_LINES,
): CloneProgressBuffer {
  if (!chunk) return buffer;
  const lines = buffer.lines.slice();
  let overwriteNext = buffer.overwriteNext;

  let i = 0;
  while (i < chunk.length) {
    const ch = chunk[i];
    if (ch === '\r') {
      if (chunk[i + 1] === '\n') {
        lines.push('');
        overwriteNext = false;
        i += 2;
      } else {
        overwriteNext = true;
        i += 1;
      }
      continue;
    }
    if (ch === '\n') {
      lines.push('');
      overwriteNext = false;
      i += 1;
      continue;
    }

    let end = i;
    while (end < chunk.length && chunk[end] !== '\r' && chunk[end] !== '\n') {
      end += 1;
    }
    const piece = chunk.slice(i, end);
    if (lines.length === 0) {
      lines.push(piece);
    } else if (overwriteNext) {
      lines[lines.length - 1] = piece;
    } else {
      lines[lines.length - 1] += piece;
    }
    overwriteNext = false;
    i = end;
  }

  const trimmed = lines.length > maxLines ? lines.slice(lines.length - maxLines) : lines;
  return { lines: trimmed, overwriteNext };
}

/** 渲染进度缓冲为可见非空行列表。 */
export function visibleProgressLines(buffer: CloneProgressBuffer): string[] {
  return buffer.lines.filter((line) => line.length > 0);
}

/** 宿主全部 `CloneRefusal` 的可读说明（目录拒绝复用 workspaceView.notOpenedReasonText）。 */
export function describeCloneRefusal(reason: CloneRefusal): string {
  switch (reason.kind) {
    case 'gitUnavailable':
      return `系统 Git 不可用：${reason.detail}`;
    case 'invalidUrl':
    case 'embeddedCredentials':
    case 'disallowedProtocol':
    case 'protectedSourcePath':
    case 'invalidFolderName':
    case 'shuttingDown':
      return reason.detail;
    case 'invalidParentDir':
      return `目标父目录不可用：${notOpenedReasonText(reason.reason)}`;
    case 'protectedTargetPath':
      return `目标路径命中受保护目录：${notOpenedReasonText(reason.reason)}`;
    case 'targetNotEmpty':
      return `目标目录非空，已拒绝覆盖：${reason.path}`;
    case 'targetNotDirectory':
      return `目标路径已存在且不是文件夹：${reason.path}`;
    case 'targetAlreadyInFlight':
      return `目标路径已有正在进行的克隆操作：${reason.path}`;
    case 'projectNotFound':
      return '目标项目不存在，请改选「打开为新项目」。';
    case 'projectArchived':
      return `目标项目「${reason.projectName}」已归档，请先恢复项目或改选「打开为新项目」。`;
    case 'store':
      return `核心库写入失败：${reason.detail}`;
  }
}

export function describeCloneStatus(status: CloneStatus): { label: string; tone: CloneViewTone } {
  switch (status) {
    case 'pending':
      return { label: '准备中', tone: 'active' };
    case 'cloning':
      return { label: '克隆中', tone: 'active' };
    case 'published':
      return { label: '已克隆待登记', tone: 'err' };
    case 'registered':
      return { label: '已完成', tone: 'ok' };
    case 'cancelled':
      return { label: '已取消', tone: 'muted' };
    case 'failed':
      return { label: '克隆失败', tone: 'err' };
    case 'unknown':
      return { label: '上次中断（状态待核对）', tone: 'err' };
  }
}

export function describeClonePlacement(placement: ClonePlacement, projects?: ProjectView[]): string {
  if (placement.mode === 'newProject') return '打开为新项目';
  const matched = projects?.find((item) => item.project.id === placement.projectId);
  return matched ? `加入项目「${matched.project.name}」` : '加入已有项目';
}

function upsertOperation(list: CloneOperationView[], op: CloneOperationView): CloneOperationView[] {
  const existing = list.find((item) => item.id === op.id);
  if (existing && !canTransitionCloneStatus(existing.status, op.status)) {
    return list;
  }
  const filtered = list.filter((item) => item.id !== op.id);
  return [op, ...filtered].slice(0, 20);
}

function mergeRecentOperations(
  existingList: CloneOperationView[],
  incomingList: CloneOperationView[],
  activeOperation: CloneOperationView | null,
): CloneOperationView[] {
  const knownById = new Map<string, CloneOperationView>();
  for (const item of existingList) {
    knownById.set(item.id, item);
  }
  if (activeOperation) {
    const prev = knownById.get(activeOperation.id);
    if (!prev || canTransitionCloneStatus(prev.status, activeOperation.status)) {
      knownById.set(activeOperation.id, activeOperation);
    }
  }
  const merged: CloneOperationView[] = [];
  const seen = new Set<string>();
  for (const incoming of incomingList) {
    seen.add(incoming.id);
    const known = knownById.get(incoming.id);
    if (known && !canTransitionCloneStatus(known.status, incoming.status)) {
      merged.push(known);
    } else {
      merged.push(incoming);
    }
  }
  if (activeOperation && !seen.has(activeOperation.id)) {
    merged.unshift(activeOperation);
  }
  return merged.slice(0, 20);
}

function noticeForTerminalOperation(op: CloneOperationView): CloneNotice | undefined {
  switch (op.status) {
    case 'registered':
      return { tone: 'ok', text: op.detail ?? `已克隆并登记到 ${op.targetPath}` };
    case 'published':
      return {
        tone: 'err',
        text:
          op.detail ??
          `仓库已完整克隆到 ${op.targetPath}，但自动登记失败。磁盘仓库已保留，可重试登记或改为打开为新项目。`,
      };
    case 'cancelled':
      return {
        tone: op.stagingRetained ? 'err' : 'active',
        text: op.detail ?? (op.stagingRetained ? `克隆已取消，暂存目录保留在 ${op.stagingDir}` : '克隆已取消。'),
      };
    case 'failed':
      return {
        tone: 'err',
        text: op.detail ?? '克隆失败。',
      };
    case 'unknown':
      return {
        tone: 'err',
        text:
          op.detail ??
          (op.stagingRetained
            ? `上次应用中断时克隆未完成，暂存目录仍留在磁盘：${op.stagingDir}`
            : '上次应用中断时克隆未完成。'),
      };
    default:
      return undefined;
  }
}

function applyRetryRegistrationOutcome(
  state: CloneDialogState,
  outcome: RetryCloneRegistrationOutcome,
): CloneDialogState {
  const locked = isCloneFormLocked(state);
  switch (outcome.outcome) {
    case 'registered': {
      const op = outcome.operation;
      return {
        ...state,
        retryingRegistrationId: undefined,
        activeOperation: locked ? state.activeOperation : op,
        recentOperations: upsertOperation(state.recentOperations, op),
        error: undefined,
        notice: { tone: 'ok', text: op.detail ?? `已完成登记：${op.targetPath}` },
      };
    }
    case 'failed': {
      const op = outcome.operation;
      return {
        ...state,
        retryingRegistrationId: undefined,
        activeOperation: locked ? state.activeOperation : op,
        recentOperations: upsertOperation(state.recentOperations, op),
        error: outcome.detail,
        notice: {
          tone: 'err',
          text: `登记仍未成功，磁盘仓库仍完好保留在 ${op.targetPath}。`,
        },
      };
    }
    case 'notEligible':
      return {
        ...state,
        retryingRegistrationId: undefined,
        error: outcome.detail,
      };
    case 'notFound':
      return {
        ...state,
        retryingRegistrationId: undefined,
        error: '未找到对应的克隆记录。',
      };
  }
}

/** 对话框纯状态机：统一驱动表单输入、自动推导、流式进度、取消竞态与登记重试。 */
export function reduceCloneDialog(state: CloneDialogState, action: CloneDialogAction): CloneDialogState {
  switch (action.type) {
    case 'reset':
      return {
        ...initialCloneDialogState({
          defaultPlacement: action.defaultPlacement,
          canAddToCurrentProject: action.canAddToCurrentProject,
        }),
        gitReadiness: state.gitReadiness,
        gitReadinessError: state.gitReadinessError,
        recentOperations: state.recentOperations,
      };
    case 'syncProjectAvailability':
      if (!action.canAddToCurrentProject && !isCloneFormLocked(state) && state.placementMode === 'addToProject') {
        return { ...state, placementMode: 'newProject' };
      }
      return state;
    case 'setGitReadiness':
      return { ...state, gitReadiness: action.readiness, gitReadinessError: undefined };
    case 'failGitReadiness':
      return {
        ...state,
        gitReadiness: null,
        gitReadinessError: `无法检查系统 Git 可用性：${String(action.error)}`,
      };
    case 'setRecentOperations':
      return {
        ...state,
        recentOperations: mergeRecentOperations(state.recentOperations, action.operations, state.activeOperation),
      };
    case 'setUrl': {
      const nextFolderName = state.folderNameManual ? state.folderName : deriveCloneFolderName(action.value);
      return {
        ...state,
        url: action.value,
        folderName: nextFolderName,
        error: undefined,
      };
    }
    case 'setParentDir':
      return { ...state, parentDir: action.value, error: undefined };
    case 'setFolderName':
      return { ...state, folderName: action.value, folderNameManual: true, error: undefined };
    case 'resetAutoFolderName':
      return {
        ...state,
        folderName: deriveCloneFolderName(state.url),
        folderNameManual: false,
        error: undefined,
      };
    case 'setPlacementMode':
      return { ...state, placementMode: action.mode, error: undefined };
    case 'beginStart':
      return {
        ...state,
        submitting: true,
        cancelling: false,
        activeOperation: null,
        error: undefined,
        notice: undefined,
        progress: emptyProgressBuffer(),
      };
    case 'finishStart': {
      if (action.outcome.outcome === 'refused') {
        return {
          ...state,
          submitting: false,
          error: describeCloneRefusal(action.outcome.reason),
        };
      }
      const op = action.outcome.operation;
      const existing = state.recentOperations.find((item) => item.id === op.id);
      const effectiveOp = existing && !canTransitionCloneStatus(existing.status, op.status) ? existing : op;
      const terminal = !isCloneActiveStatus(effectiveOp.status);
      return {
        ...state,
        submitting: false,
        activeOperation: effectiveOp,
        recentOperations: upsertOperation(state.recentOperations, effectiveOp),
        error: undefined,
        notice: terminal
          ? noticeForTerminalOperation(effectiveOp)
          : { tone: 'active', text: `正在克隆到 ${effectiveOp.targetPath}…` },
      };
    }
    case 'failStart':
      return {
        ...state,
        submitting: false,
        error: `发起克隆失败：${String(action.error)}`,
      };
    case 'receiveProgress': {
      const event = action.event;
      const nextRecent = event.operation
        ? upsertOperation(state.recentOperations, event.operation)
        : state.recentOperations;
      if (!state.activeOperation || state.activeOperation.id !== event.operationId) {
        return { ...state, recentOperations: nextRecent };
      }
      const incomingStatus = event.operation?.status ?? event.status;
      if (!canTransitionCloneStatus(state.activeOperation.status, incomingStatus)) {
        return { ...state, recentOperations: nextRecent };
      }
      const nextProgress = event.chunk ? appendCloneProgressChunk(state.progress, event.chunk) : state.progress;
      const nextOp = event.operation ?? { ...state.activeOperation, status: incomingStatus };
      const terminal = !isCloneActiveStatus(nextOp.status);
      return {
        ...state,
        activeOperation: nextOp,
        recentOperations: nextRecent,
        progress: nextProgress,
        cancelling: terminal ? false : state.cancelling,
        notice: terminal ? noticeForTerminalOperation(nextOp) : state.notice,
      };
    }
    case 'beginCancel':
      return {
        ...state,
        cancelling: true,
        error: undefined,
        notice: { tone: 'active', text: '正在终止克隆进程并清理暂存目录…' },
      };
    case 'finishCancel': {
      if (action.outcome.outcome === 'notFound') {
        return {
          ...state,
          cancelling: false,
          error: '未找到对应的克隆记录。',
        };
      }
      const op = action.outcome.operation;
      const nextActive =
        state.activeOperation?.id === op.id
          ? canTransitionCloneStatus(state.activeOperation.status, op.status)
            ? op
            : state.activeOperation
          : state.activeOperation;
      const notice =
        action.outcome.outcome === 'alreadyFinished'
          ? (noticeForTerminalOperation(nextActive ?? op) ?? { tone: 'active', text: '该克隆在取消前已结束。' })
          : noticeForTerminalOperation(nextActive ?? op);
      return {
        ...state,
        cancelling: false,
        activeOperation: nextActive,
        recentOperations: upsertOperation(state.recentOperations, op),
        notice,
      };
    }
    case 'failCancel':
      return {
        ...state,
        cancelling: false,
        error: `取消克隆失败：${String(action.error)}`,
      };
    case 'beginRetryRegistration':
      return {
        ...state,
        retryingRegistrationId: action.operationId,
        error: undefined,
      };
    case 'finishRetryRegistration':
      return applyRetryRegistrationOutcome(state, action.outcome);
    case 'failRetryRegistration':
      return {
        ...state,
        retryingRegistrationId: undefined,
        error: `重试登记失败：${String(action.error)}`,
      };
    case 'selectRecentOperation':
      if (isCloneFormLocked(state)) return state;
      return {
        ...state,
        activeOperation: action.operation,
        progress: emptyProgressBuffer(),
        error: undefined,
        notice: noticeForTerminalOperation(action.operation),
      };
    case 'clearNotice':
      return { ...state, notice: undefined, error: undefined };
  }
}
