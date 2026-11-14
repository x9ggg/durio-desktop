import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import {
  adjacentConflict,
  conflictEdit,
  conflictHighlights,
  conflictView,
  type ConflictChoice,
} from './conflictView.ts';

test('text buffers expose both sides of ordinary and diff3 conflict blocks without repository state', () => {
  const text =
    'before\n<<<<<<< HEAD\ncurrent\n=======\nincoming\n>>>>>>> topic\nbetween\n<<<<<<< ours\nlocal\n||||||| base\nancestor\n=======\nremote\n>>>>>>> theirs\nafter';
  const view = conflictView(text);
  assert.equal(view.count, '2 处冲突');
  assert.equal(view.hasMarkers, true);
  assert.deepEqual(
    view.blocks.map((b) => ({
      line: b.line,
      current: text.slice(b.current.start, b.current.end),
      incoming: text.slice(b.incoming.start, b.incoming.end),
      source: text.slice(b.start, b.end),
    })),
    [
      {
        line: 2,
        current: 'current\n',
        incoming: 'incoming\n',
        source: '<<<<<<< HEAD\ncurrent\n=======\nincoming\n>>>>>>> topic\n',
      },
      {
        line: 8,
        current: 'local\n',
        incoming: 'remote\n',
        source: '<<<<<<< ours\nlocal\n||||||| base\nancestor\n=======\nremote\n>>>>>>> theirs\n',
      },
    ],
  );
});

test('each block action keeps the chosen content and removes only that block including its ancestor', () => {
  const source = '<<<<<<< ours\nlocal\n||||||| base\nancestor\n=======\nremote\n>>>>>>> theirs\n';
  const text = `before\n${source}middle\n${source}after`;
  const block = conflictView(text).blocks[1]!;
  const choices: Array<[ConflictChoice, string]> = [
    ['current', 'local\n'],
    ['incoming', 'remote\n'],
    ['both', 'local\nremote\n'],
  ];
  for (const [choice, kept] of choices) {
    const edit = conflictEdit(text, block, choice);
    assert.ok(edit, 'a valid block offers an ordinary text replacement');
    assert.equal(text.slice(0, edit.start) + edit.text + text.slice(edit.end), `before\n${source}middle\n${kept}after`);
  }
  assert.equal(
    conflictEdit(text.replace('local', 'changed'), conflictView(text).blocks[0]!, 'both'),
    undefined,
    'an obsolete block never edits changed text',
  );
  assert.equal(
    conflictEdit(text.replace(/=======/g, 'broken'), block, 'current'),
    undefined,
    'damaged markers cannot be acted on',
  );
});

test('previous and next conflict navigation follows source order and wraps around the buffer', () => {
  const source = '<<<<<<< ours\na\n=======\nb\n>>>>>>> theirs\n';
  const blocks = conflictView(`before\n${source}between\n${source}after`).blocks;
  const first = blocks[0]!;
  const last = blocks[1]!;
  assert.equal(adjacentConflict(blocks, 0, 'next'), first);
  assert.equal(adjacentConflict(blocks, first.start, 'next'), last);
  assert.equal(adjacentConflict(blocks, first.start, 'previous'), last);
  assert.equal(adjacentConflict(blocks, last.start, 'next'), first);
  assert.equal(adjacentConflict(blocks, last.end, 'previous'), last);
  assert.equal(adjacentConflict(blocks, first.start + 1, 'previous'), first);
  assert.equal(adjacentConflict([], 0, 'next'), undefined);
  assert.equal(adjacentConflict([first], first.start, 'previous'), first);
});

test('malformed and nested fragments have no actions while residual marker warnings remain visible', () => {
  const fragments = [
    '<<<<<<< ours\nunfinished',
    '=======\nstray separator',
    '>>>>>>> theirs',
    '||||||| base\nstray ancestor',
    '<<<<<<< ours\na\n=======\nb\n=======\nc\n>>>>>>> theirs',
    '<<<<<<< ours\na\n=======\nb\n||||||| base\nc\n>>>>>>> theirs',
    '<<<<<<< ours\na\n||||||| base\nb\n||||||| twice\nc\n=======\nd\n>>>>>>> theirs',
    '<<<<<<< ours\na\n=======\nb\n>>>>>>>> theirs',
    '<<<<<<< ours\na\n======= invalid label\nb\n>>>>>>> theirs',
    '<<<<<<< outer\na\n<<<<<<< inner\nb\n=======\nc\n>>>>>>> inner\n=======\nd\n>>>>>>> outer',
  ];
  for (const text of fragments) {
    assert.deepEqual(conflictView(text), { blocks: [], count: '0 处冲突', hasMarkers: true }, text);
  }
  for (const text of ['', 'ordinary text\n', '  <<<<<<< indented\n', '<<<<<< short\n', '>>>>>>>expression\n']) {
    assert.deepEqual(conflictView(text), { blocks: [], count: '0 处冲突', hasMarkers: false }, text);
  }
});

test('conflict highlights identify the current and incoming text without highlighting the common ancestor', () => {
  const text = '<<<<<<< ours\nlocal\n||||||| base\nancestor\n=======\nremote\n>>>>>>> theirs\n';
  assert.deepEqual(
    conflictHighlights(conflictView(text).blocks).map((span) => ({
      side: span.side,
      label: span.label,
      text: text.slice(span.start, span.end),
    })),
    [
      { side: 'current', label: '当前更改', text: 'local\n' },
      { side: 'incoming', label: '传入更改', text: 'remote\n' },
    ],
  );
  assert.deepEqual(conflictHighlights([]), []);
});

test('conflict ranges preserve CRLF empty sides custom marker sizes and a final line without newline', () => {
  const text = '🌳\r\n<<<<<<<<< ours\r\n=========\r\nremote\r\n>>>>>>>>> theirs';
  const view = conflictView(text);
  assert.equal(view.count, '1 处冲突');
  const block = view.blocks[0]!;
  assert.equal(text.slice(block.current.start, block.current.end), '');
  assert.equal(text.slice(block.incoming.start, block.incoming.end), 'remote\r\n');
  assert.equal(block.line, 2);
  assert.equal(block.start, 4);
  assert.equal(block.end, text.length);
});
