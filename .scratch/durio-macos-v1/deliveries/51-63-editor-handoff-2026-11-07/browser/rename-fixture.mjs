import { MonacoBinding } from '/src/monacoBinding.ts';
import { followEditor } from '/src/editorView.ts';
import { monaco, workspaceEdits } from '/src/monaco.ts';

const a = '/synthetic-handoff/a.ts';
const b = '/synthetic-handoff/b.ts';
const inputs = new Map([
  [a, 'export const alpha = 1;\n'],
  [b, 'import { alpha } from "./a";\nconsole.log(alpha);\n'],
]);
const release = Promise.withResolvers();
const events = [];
let state;
const control = followEditor(
  {
    open: async (target) => {
      const text = inputs.get(target);
      return {
        outcome: 'opened',
        file: {
          path: target,
          target,
          inWorkspace: target.split('/').at(-1),
          version: { sha256: 'synthetic-' + target, size: text.length },
          content: { kind: 'text', text, encoding: 'utf8', eol: 'lf', mixedEol: false, readOnly: null },
        },
      };
    },
    check: async () => [],
    recover: async () => [],
    putDraft: async () => 1,
    answerProbe: (_id, _workspace, answer) => {
      events.push({ probe: answer });
      return release.promise;
    },
  },
  (next) => {
    state = next;
  },
);
const binding = new MonacoBinding(control);
binding.mount(document.querySelector('#editor'), () => {});
await control.attach('w');
await control.open(b);
await control.open(a);
binding.follow(state);
const instance = monaco.editor.getEditors()[0];
const editorUri = instance.getModel().uri;
const allModels = monaco.editor.getModels();
const getWorker = await monaco.typescript.getTypeScriptWorker();
await getWorker(...allModels.map((model) => model.uri));
const realWorkspaceEdits = workspaceEdits();
const guardedApply = realWorkspaceEdits.apply;
realWorkspaceEdits.apply = function (input, options) {
  const edits = Array.isArray(input) ? input : input.edits;
  events.push({ bulk: [...new Set(edits.map((edit) => edit.resource.fsPath))].sort() });
  return guardedApply.call(this, input, options);
};
globalThis.handoffFixture = {
  protect: () => {
    void control.gateEvent({ kind: 'probe', request: { id: 'hold-b', workspaceId: 'w', targets: [b] } });
    return editorUri.fsPath;
  },
  release: () => release.resolve(),
  read: () => ({
    events,
    a: binding.snapshot(a).text,
    b: binding.snapshot(b).text,
  }),
};
instance.setPosition({ lineNumber: 1, column: 16 });
instance.focus();
