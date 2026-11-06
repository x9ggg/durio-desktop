// Rust Buffers/CoreStore 回归的前端半边：只收集真实控制器交给宿主的请求，不模拟持久化。
import type { BufferDraft, OpenedFile } from '@durio/protocol';
import { followEditor, type EditorState } from '../../../src/editorView.ts';

const input: { workspaceId: string; otherId: string; files: OpenedFile[] } = JSON.parse(process.argv[2]!);
const commands: Array<{ kind: 'put'; draft: BufferDraft } | { kind: 'drop'; workspaceId: string; target: string }> = [];
let state: EditorState = { tabs: [], opening: false };
const unexpected = async (): Promise<never> => {
  throw new Error('this scenario never writes a Workspace file');
};
const editor = followEditor(
  {
    open: async (path) => ({ outcome: 'opened', file: input.files.find((f) => f.path === path)! }),
    save: unexpected,
    saveAs: unexpected,
    check: async () => [],
    recover: async () => [],
    putDraft: async (draft) => {
      commands.push({ kind: 'put', draft });
    },
    dropDraft: async (workspaceId, target) => {
      commands.push({ kind: 'drop', workspaceId, target });
    },
    recordDecision: unexpected,
    answerGate: unexpected,
  },
  (next) => {
    state = next;
  },
);
const snapshot = (text: string) => ({ text, revision: 2, eol: 'lf' as const });
await editor.attach(input.workspaceId);
for (const file of input.files) {
  await editor.open(file.path);
  editor.loaded(file.target, state.tabs.find((t) => t.key === file.target)!.generation, { revision: 1, eol: 'lf' });
  editor.edited(file.target, 2, 'lf');
  await editor.persist(file.target, snapshot('first edit\n'));
}
await editor.attach(input.otherId);
await editor.persist(input.files[0]!.target, snapshot('latest edit\n'));
editor.close(input.files[1]!.target);
await editor.resolveClose('discard', snapshot('discarded edit\n'));
console.log(JSON.stringify(commands));
