import fs from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

// Self-contained so the same tested function can project an MCP result inside functions.exec.
export function summarizeThreadResult(result, options = {}) {
  const maxChars = options.maxChars ?? 8000;
  const maxItemChars = options.maxItemChars ?? 1200;
  const maxTurns = options.maxTurns ?? 2;
  const error = (message) => ({ status: 'error', message });
  if (
    !Number.isSafeInteger(maxChars) ||
    maxChars < 1024 ||
    maxChars > 32000 ||
    !Number.isSafeInteger(maxItemChars) ||
    maxItemChars < 1 ||
    !Number.isSafeInteger(maxTurns) ||
    maxTurns < 1 ||
    maxTurns > 8
  )
    return error('invalid summary limits');
  if (typeof result === 'string') {
    try {
      result = JSON.parse(result);
    } catch {
      return error('tool result is not JSON');
    }
  }
  if (!result || typeof result !== 'object' || result.isError === true)
    return error('thread tool failed; no success payload was parsed');
  let payload = Array.isArray(result.turns) ? result : result.structuredContent;
  if (!Array.isArray(payload?.turns)) {
    payload = undefined;
    if (result.content !== undefined && !Array.isArray(result.content)) return error('unexpected tool content shape');
    for (const item of result.content ?? []) {
      if (!item || item.type !== 'text' || typeof item.text !== 'string') continue;
      try {
        const candidate = JSON.parse(item.text);
        if (Array.isArray(candidate?.turns)) {
          payload = candidate;
          break;
        }
      } catch {
        /* Non-JSON text is not a successful thread response. */
      }
    }
  }
  if (
    !payload?.thread ||
    typeof payload.thread.id !== 'string' ||
    !Array.isArray(payload.turns) ||
    !payload.page ||
    typeof payload.page.hasMore !== 'boolean'
  )
    return error('unexpected thread success shape');
  if (payload.page.hasMore && typeof payload.page.nextCursor !== 'string')
    return error('history has more turns but no usable cursor');
  const clip = (text, limit) => (typeof text === 'string' ? text.slice(0, limit) : '');
  const summary = {
    status: 'ok',
    thread: {
      id: payload.thread.id,
      title: clip(payload.thread.title, 200),
      status: clip(payload.thread.status?.type, 80),
    },
    page: { hasMore: payload.page.hasMore, nextCursor: payload.page.nextCursor ?? null },
    truncated: payload.turns.length > maxTurns,
    turns: [],
  };
  for (const turn of payload.turns.slice(0, maxTurns)) {
    if (!turn || typeof turn.id !== 'string' || !Array.isArray(turn.items)) return error('unexpected turn shape');
    const messages = [];
    let commentary;
    for (const item of turn.items) {
      if (!item || typeof item !== 'object') return error('unexpected message shape');
      let role;
      let content;
      if (item.type === 'userMessage') {
        if (!Array.isArray(item.content)) return error('unexpected user message content');
        role = 'user';
        content = item.content
          .filter((block) => block?.type === 'text' && typeof block.text === 'string')
          .map((block) => block.text)
          .join('\n');
      } else if (item.type === 'agentMessage' && ['final_answer', 'final'].includes(item.phase)) {
        role = 'assistant';
        content = item.text;
      } else if (item.type === 'agentMessage' && item.phase === 'commentary') commentary = item.text;
      if (role)
        messages.push({ role, text: clip(content, maxItemChars), truncated: (content?.length ?? 0) > maxItemChars });
    }
    if (!messages.some((item) => item.role === 'assistant') && commentary)
      messages.push({
        role: 'progress',
        text: clip(commentary, maxItemChars),
        truncated: commentary.length > maxItemChars,
      });
    summary.turns.push({
      id: turn.id,
      status: clip(turn.status, 80),
      durationMs: typeof turn.durationMs === 'number' ? turn.durationMs : null,
      omittedItems: turn.items.length - messages.length,
      messages,
    });
  }
  // Preserve exact IDs/cursor. Reduce message content before dropping older turns.
  while (JSON.stringify(summary).length > maxChars) {
    summary.truncated = true;
    const longest = summary.turns.flatMap((turn) => turn.messages).sort((a, b) => b.text.length - a.text.length)[0];
    if (longest?.text.length > 80) {
      longest.text = longest.text.slice(0, Math.floor(longest.text.length / 2));
      longest.truncated = true;
    } else if (summary.turns.length) summary.turns.pop();
    else return error('thread identifiers/cursor exceed the output budget; request a smaller page');
  }
  return summary;
}

async function main() {
  if (process.argv[2] === '--function') {
    console.log(summarizeThreadResult.toString());
    return;
  }
  let input = '';
  if (process.argv[2]) input = await fs.readFile(process.argv[2], 'utf8');
  else for await (const chunk of process.stdin) input += chunk.toString();
  const result = summarizeThreadResult(input);
  console.log(JSON.stringify(result));
  if (result.status !== 'ok') process.exitCode = 1;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error.message);
    process.exitCode = 1;
  });
}
