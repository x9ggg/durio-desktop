import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import {
  EVENT_EDIT_HISTORY,
  dispatchEditHistoryAction,
  followEditHistoryMenu,
  isEditHistoryAction,
  parseEditHistoryAction,
  type EditHistoryAction,
  type EditHistoryElement,
  type EditHistoryEnv,
  type EditHistoryMonacoDiffEditor,
  type EditHistoryMonacoEditor,
} from './editHistoryMenu.ts';

function fakeMonacoEditor(focused: boolean) {
  const calls: Array<[string | null | undefined, string, unknown]> = [];
  const editor: EditHistoryMonacoEditor = {
    hasTextFocus: () => focused,
    trigger: (source, handlerId, payload) => {
      calls.push([source, handlerId, payload]);
    },
  };
  return { editor, calls };
}

function fakeDiffEditor(modified: EditHistoryMonacoEditor): EditHistoryMonacoDiffEditor {
  return {
    getModifiedEditor: () => modified,
  };
}

function closestMatching(...matchedSelectors: string[]): NonNullable<EditHistoryElement['closest']> {
  const matched = new Set(matchedSelectors);
  return (selectorList) =>
    selectorList
      .split(',')
      .map((part) => part.trim())
      .some((part) => matched.has(part))
      ? {}
      : null;
}

function fakeEnv(options: {
  editors?: readonly EditHistoryMonacoEditor[];
  diffEditors?: readonly EditHistoryMonacoDiffEditor[];
  activeElement?: EditHistoryElement | null;
}) {
  const execCalls: EditHistoryAction[] = [];
  const env: EditHistoryEnv = {
    monaco: {
      getEditors: () => options.editors ?? [],
      getDiffEditors: () => options.diffEditors ?? [],
    },
    activeElement: options.activeElement ?? null,
    execCommand: (action) => {
      execCalls.push(action);
      return true;
    },
  };
  return { env, execCalls };
}

test('isEditHistoryAction accepts only undo and redo and exports durio-edit-history event name', () => {
  assert.equal(EVENT_EDIT_HISTORY, 'durio-edit-history');
  assert.equal(isEditHistoryAction('undo'), true);
  assert.equal(isEditHistoryAction('redo'), true);
  assert.equal(isEditHistoryAction('cut'), false);
  assert.equal(isEditHistoryAction('UNDO'), false);
  assert.equal(isEditHistoryAction(null), false);
  assert.equal(isEditHistoryAction(undefined), false);
  assert.equal(isEditHistoryAction(123), false);
});

test('dispatchEditHistoryAction prioritizes focused normal Monaco editor over native elements', () => {
  const blurred = fakeMonacoEditor(false);
  const focused = fakeMonacoEditor(true);
  const { env, execCalls } = fakeEnv({
    editors: [blurred.editor, focused.editor],
    activeElement: { tagName: 'TEXTAREA' },
  });

  assert.equal(dispatchEditHistoryAction('undo', env), 'monaco');
  assert.equal(dispatchEditHistoryAction('redo', env), 'monaco');
  assert.deepEqual(blurred.calls, []);
  assert.deepEqual(focused.calls, [
    ['menu', 'undo', null],
    ['menu', 'redo', null],
  ]);
  assert.deepEqual(execCalls, []);
});

test('dispatchEditHistoryAction routes to focused diff modified Monaco editor', () => {
  const blurredNormal = fakeMonacoEditor(false);
  const blurredDiff = fakeMonacoEditor(false);
  const focusedDiff = fakeMonacoEditor(true);
  const { env, execCalls } = fakeEnv({
    editors: [blurredNormal.editor],
    diffEditors: [fakeDiffEditor(blurredDiff.editor), fakeDiffEditor(focusedDiff.editor)],
    activeElement: { tagName: 'TEXTAREA' },
  });

  assert.equal(dispatchEditHistoryAction('undo', env), 'monaco');
  assert.deepEqual(blurredNormal.calls, []);
  assert.deepEqual(blurredDiff.calls, []);
  assert.deepEqual(focusedDiff.calls, [['menu', 'undo', null]]);
  assert.deepEqual(execCalls, []);
});

test('dispatchEditHistoryAction falls back to execCommand for editable native inputs, textareas, and contentEditable', () => {
  for (const activeElement of [
    { tagName: 'TEXTAREA' },
    { tagName: 'textarea' },
    { tagName: 'INPUT' },
    { tagName: 'INPUT', type: 'text' },
    { tagName: 'INPUT', type: 'SEARCH' },
    { tagName: 'INPUT', type: 'password' },
    { tagName: 'DIV', isContentEditable: true },
    {
      tagName: 'TEXTAREA',
      closest: closestMatching('.monaco-editor', '.monaco-editor .find-widget', '.monaco-editor .find-widget textarea'),
    },
  ] satisfies EditHistoryElement[]) {
    const { env, execCalls } = fakeEnv({ activeElement });
    assert.equal(dispatchEditHistoryAction('undo', env), 'dom');
    assert.equal(dispatchEditHistoryAction('redo', env), 'dom');
    assert.deepEqual(execCalls, ['undo', 'redo']);
  }
});

test('dispatchEditHistoryAction ignores xterm helper textarea, monaco internal textarea, non-text inputs, readOnly/disabled controls, and non-editable elements', () => {
  const ignoredElements: Array<EditHistoryElement | null | undefined> = [
    null,
    undefined,
    {},
    { tagName: 'DIV' },
    { tagName: 'BUTTON' },
    { tagName: 'TEXTAREA', disabled: true },
    { tagName: 'TEXTAREA', readOnly: true },
    { tagName: 'INPUT', type: 'button' },
    { tagName: 'INPUT', type: 'submit' },
    { tagName: 'INPUT', type: 'reset' },
    { tagName: 'INPUT', type: 'image' },
    { tagName: 'INPUT', type: 'checkbox' },
    { tagName: 'INPUT', type: 'radio' },
    { tagName: 'INPUT', type: 'file' },
    { tagName: 'INPUT', type: 'hidden' },
    { tagName: 'INPUT', type: 'range' },
    { tagName: 'INPUT', type: 'color' },
    {
      tagName: 'TEXTAREA',
      closest: closestMatching('.xterm-helper-textarea'),
    },
    {
      tagName: 'TEXTAREA',
      closest: closestMatching('.monaco-editor .inputarea'),
    },
    {
      tagName: 'DIV',
      isContentEditable: true,
      closest: closestMatching('.monaco-editor .native-edit-context'),
    },
  ];

  for (const activeElement of ignoredElements) {
    const { env, execCalls } = fakeEnv({ activeElement });
    assert.equal(dispatchEditHistoryAction('undo', env), 'none');
    assert.deepEqual(execCalls, []);
  }
});

test('parseEditHistoryAction extracts valid actions and rejects malformed payloads', () => {
  assert.equal(parseEditHistoryAction({ action: 'undo' }), 'undo');
  assert.equal(parseEditHistoryAction({ action: 'redo' }), 'redo');
  assert.equal(parseEditHistoryAction({ action: 'paste' }), undefined);
  assert.equal(parseEditHistoryAction({}), undefined);
  assert.equal(parseEditHistoryAction(null), undefined);
  assert.equal(parseEditHistoryAction('undo'), undefined);
});

test('followEditHistoryMenu dispatches valid events, ignores invalid payloads, and handles unmount races', async () => {
  let listener: ((payload: unknown) => void) | undefined;
  let unlistenCalls = 0;
  let resolveListen!: (stop: () => void) => void;
  const { env, execCalls } = fakeEnv({ activeElement: { tagName: 'TEXTAREA' } });

  const stop = followEditHistoryMenu((onPayload) => {
    listener = onPayload;
    return new Promise((resolve) => {
      resolveListen = resolve;
    });
  }, env);

  listener?.({ action: 'undo' });
  listener?.({ action: 'invalid' });
  listener?.(null);
  assert.deepEqual(execCalls, ['undo']);

  // Normal resolve then unmount invokes unlisten once and stops further dispatches.
  resolveListen(() => {
    unlistenCalls += 1;
  });
  await Promise.resolve();
  stop();
  stop();
  assert.equal(unlistenCalls, 1);
  listener?.({ action: 'redo' });
  assert.deepEqual(execCalls, ['undo']);

  // Unmount before listen resolves immediately invokes the late unlisten handle.
  let lateUnlistenCalls = 0;
  let resolveLate!: (stop: () => void) => void;
  const stopEarly = followEditHistoryMenu(
    () =>
      new Promise((resolve) => {
        resolveLate = resolve;
      }),
    env,
  );
  stopEarly();
  resolveLate(() => {
    lateUnlistenCalls += 1;
  });
  await Promise.resolve();
  assert.equal(lateUnlistenCalls, 1);

  // Rejected subscription is swallowed cleanly without unhandled rejection.
  const stopRejected = followEditHistoryMenu(() => Promise.reject(new Error('offline')), env);
  await Promise.resolve();
  stopRejected();
});
