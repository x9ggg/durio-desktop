// 节点间夹具：保留真实编辑器控制器、Monaco Binding 与去抖，只替换浏览器模型和 IPC 传输。
import { createInterface } from 'node:readline';
import { mock } from 'node:test';
import { strict as assert } from 'node:assert';
import type {
  BufferDraft,
  BufferGateEvent,
  DiskState,
  EditorProbeAnswer,
  GateChoice,
  OpenedFile,
  SaveAs,
  SaveAsOutcome,
  SaveFile,
  SaveOutcome,
} from '@durio/protocol';
import { externalView, followEditor, isDirty, type EditorState } from '../editorView.ts';
import { made, typeInEditor } from './monaco.fixture.ts';
import { MonacoBinding } from './monacoBinding.fixture.ts';

type Ipc =
  | { kind: 'put'; draft: BufferDraft }
  | { kind: 'drop'; workspaceId: string; target: string }
  | { kind: 'save'; request: SaveFile }
  | { kind: 'saveAs'; request: SaveAs }
  | { kind: 'answer'; id: string; choice: GateChoice }
  | { kind: 'probe'; id: string; workspaceId: string; answer: EditorProbeAnswer };
type Command =
  | { kind: 'edit'; text: string; revision: number }
  | { kind: 'flushDrafts' }
  | { kind: 'chooseQuitDiscard'; id: string }
  | { kind: 'cancelQuit' }
  | { kind: 'startSave'; fromGate?: boolean }
  | { kind: 'finishSave'; result: SaveOutcome }
  | { kind: 'diskChanged'; disk: DiskState }
  | { kind: 'startSaveAs'; path: string }
  | { kind: 'finishSaveAs'; result: SaveAsOutcome }
  | { kind: 'probeDone'; id: string }
  | { kind: 'gate'; event: BufferGateEvent };

const { workspaceId, file }: { workspaceId: string; file: OpenedFile } = JSON.parse(process.argv[2]!);
const outgoing: Ipc[] = [];
const probeReplies = new Map<string, PromiseWithResolvers<void>>();
let saveReply: ((result: SaveOutcome) => void) | undefined;
let saveAsReply: ((result: SaveAsOutcome) => void) | undefined;
let saving: Promise<unknown> | undefined;
let disk: DiskState | undefined;
let state: EditorState = { tabs: [], opening: false };
const unexpected = async (): Promise<never> => {
  throw new Error('unexpected editor IPC');
};
const editor = followEditor(
  {
    open: async () => ({ outcome: 'opened', file }),
    save: (request) => {
      outgoing.push({ kind: 'save', request });
      return new Promise((resolve) => {
        saveReply = resolve;
      });
    },
    saveAs: (request) => {
      outgoing.push({ kind: 'saveAs', request });
      return new Promise((resolve) => {
        saveAsReply = resolve;
      });
    },
    check: async () => (disk ? [disk] : []),
    recover: async () => [],
    putDraft: async (draft) => {
      outgoing.push({ kind: 'put', draft });
      return 1; // 这两个夹具只转交 put，真实持久化回执由各自的 Rust 测试核对。
    },
    dropDraft: async (owner, target) => {
      outgoing.push({ kind: 'drop', workspaceId: owner, target });
    },
    recordDecision: unexpected,
    answerGate: async (id, choice) => {
      outgoing.push({ kind: 'answer', id, choice });
    },
    answerProbe: (id, workspaceId, answer) => {
      const finished = Promise.withResolvers<void>();
      probeReplies.set(id, finished);
      outgoing.push({ kind: 'probe', id, workspaceId, answer });
      return finished.promise;
    },
  },
  (next) => {
    state = next;
  },
);
mock.timers.enable({ apis: ['setTimeout'] });
const binding = new MonacoBinding(editor);
Reflect.set(globalThis, 'document', { documentElement: {} });
Reflect.set(globalThis, 'getComputedStyle', () => ({
  getPropertyValue: () => 'monospace',
}));
const unmount = binding.mount({} as HTMLElement, () => {});
await editor.attach(workspaceId);
await editor.open(file.path);
binding.follow(state);
assert.equal(made.length, 1, 'fixture has one real Binding model');

for await (const line of createInterface({ input: process.stdin })) {
  const command: Command = JSON.parse(line);
  switch (command.kind) {
    case 'edit':
      typeInEditor(command.text, command.revision);
      break;
    case 'flushDrafts':
      mock.timers.tick(401);
      await new Promise<void>((resolve) => setImmediate(resolve));
      break;
    case 'chooseQuitDiscard':
      editor.beginQuit(command.id);
      assert.equal(await editor.chooseQuit(command.id, file.target, 'discard', binding.snapshot(file.target)), true);
      break;
    case 'cancelQuit':
      editor.cancelQuit();
      binding.resume();
      break;
    case 'startSave':
      assert.equal(saving, undefined);
      saving = command.fromGate
        ? editor.resolveHostGate('save', (key) => binding.snapshot(key))
        : editor.save(file.target, binding.snapshot(file.target));
      assert.ok(saveReply, 'the real controller issued its save');
      break;
    case 'finishSave':
      assert.ok(saveReply && saving);
      saveReply(command.result);
      await saving;
      saveReply = undefined;
      saving = undefined;
      break;
    case 'diskChanged':
      disk = command.disk;
      await editor.fileEvent({ kind: 'changed', workspaceId, paths: [file.target] });
      break;
    case 'startSaveAs': {
      const tab = state.tabs[0]!;
      assert.ok(externalView(tab)?.actions.includes('saveAs'), 'the actual conflict offers Save As');
      editor.startSaveAs(tab.key);
      saving = editor.saveAs(command.path, binding.snapshot(tab.key));
      assert.ok(saveAsReply, 'the real controller issued its Save As');
      break;
    }
    case 'finishSaveAs':
      assert.ok(saveAsReply && saving);
      saveAsReply(command.result);
      await saving;
      saveAsReply = undefined;
      saving = undefined;
      binding.follow(state);
      break;
    case 'gate':
      void editor.gateEvent(command.event);
      break;
    case 'probeDone':
      probeReplies.get(command.id)!.resolve();
      probeReplies.delete(command.id);
      await new Promise<void>((resolve) => setImmediate(resolve));
      break;
  }
  const tab = state.tabs[0]!;
  console.log(
    JSON.stringify({
      outgoing: outgoing.splice(0),
      dirty: isDirty(tab),
      text: binding.snapshot(tab.key).text,
      saveAsProblem: state.savingAs?.problem,
    }),
  );
}
unmount();
