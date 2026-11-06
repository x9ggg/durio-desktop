import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import test from 'node:test';
import { summarizeThreadResult } from './thread-summary.mjs';

function response(items) {
  return {
    isError: false,
    content: [
      {
        type: 'text',
        text: JSON.stringify({
          thread: { id: 'thread-1', title: 'Exact title', status: { type: 'active' } },
          page: { hasMore: true, nextCursor: 'opaque-cursor:keep-exact' },
          turns: [{ id: 'turn-1', status: 'inProgress', items }],
        }),
      },
    ],
  };
}

test('tool errors and malformed success payloads are bounded failures', () => {
  assert.equal(summarizeThreadResult({ ...response([]), isError: true }).status, 'error');
  assert.equal(summarizeThreadResult({ content: [{ type: 'text', text: 'not JSON' }] }).status, 'error');
  assert.equal(summarizeThreadResult({ turns: [] }).status, 'error');
  assert.equal(summarizeThreadResult({ content: {} }).status, 'error');
  assert.equal(summarizeThreadResult(response([{ type: 'userMessage', content: {} }])).status, 'error');
  assert.equal(summarizeThreadResult(response([]), { maxChars: 10 }).status, 'error');
});

test('only requests, final answers and the latest progress reach the compact view', () => {
  const result = summarizeThreadResult(
    response([
      { type: 'userMessage', content: [{ type: 'text', text: 'the request' }] },
      { type: 'commandExecution', command: 'COMMAND_BODY_MUST_NOT_LEAK' },
      { type: 'reasoning', summary: ['INTERNAL_ITEM_MUST_NOT_LEAK'] },
      { type: 'agentMessage', phase: 'commentary', text: 'old progress' },
      { type: 'agentMessage', phase: 'commentary', text: 'latest progress' },
    ]),
  );
  assert.deepEqual(
    result.turns[0].messages.map((item) => item.text),
    ['the request', 'latest progress'],
  );
  assert.equal(result.page.nextCursor, 'opaque-cursor:keep-exact');
  assert.equal(result.turns[0].omittedItems, 3);
  assert(!JSON.stringify(result).includes('MUST_NOT_LEAK'));
});

test('the complete serialized result obeys the budget without corrupting cursors', () => {
  const result = summarizeThreadResult(
    response(
      Array.from({ length: 40 }, () => ({
        type: 'agentMessage',
        phase: 'final_answer',
        text: 'large "quoted" response\n'.repeat(500),
      })),
    ),
    { maxChars: 2000 },
  );
  assert.equal(result.status, 'ok');
  assert(JSON.stringify(result).length <= 2000);
  assert.equal(result.truncated, true);
  assert.equal(result.page.nextCursor, 'opaque-cursor:keep-exact');
});

test('the exported loader function is self-contained and uses the same projection', () => {
  const loaded = Function(`"use strict"; return (${summarizeThreadResult.toString()});`)();
  const input = response([{ type: 'agentMessage', phase: 'final_answer', text: 'done' }]);
  assert.deepEqual(loaded(input), summarizeThreadResult(input));
});

test('the CLI projects a tool response received on stdin', () => {
  const result = spawnSync(process.execPath, [fileURLToPath(new URL('./thread-summary.mjs', import.meta.url))], {
    input: JSON.stringify(response([])),
    encoding: 'utf8',
  });
  assert.equal(result.status, 0, result.stderr);
  assert.equal(JSON.parse(result.stdout).page.nextCursor, 'opaque-cursor:keep-exact');
});
