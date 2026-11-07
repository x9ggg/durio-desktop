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
    open: async (path) => ({
      outcome: 'opened',
      file: input.files.find((f) => f.path === path)!,
    }),
    save: unexpected,
    saveAs: unexpected,
    check: async () => [],
    recover: async () => [],
    putDraft: async (draft) => {
      commands.push({ kind: 'put', draft });
      return 1; // 这两个夹具只转交 put，真实持久化回执由各自的 Rust 测试核对。
    },
    dropDraft: async (workspaceId, target) => {
      commands.push({ kind: 'drop', workspaceId, target });
    },
    recordDecision: unexpected,
    answerGate: unexpected,
    answerProbe: unexpected,
  },
  (next) => {
    state = next;
  },
);
const snapshot = (key: string, text: string) => ({
  generation: state.tabs.find((t) => t.key === key)!.generation,
  text,
  revision: 2,
  eol: 'lf' as const,
});
await editor.attach(input.workspaceId);
for (const file of input.files) {
  await editor.open(file.path);
  editor.loaded(file.target, state.tabs.find((t) => t.key === file.target)!.generation, { revision: 1, eol: 'lf' });
  editor.edited(file.target, state.tabs.find((t) => t.key === file.target)!.generation, { revision: 2, eol: 'lf' });
  await editor.persist(file.target, snapshot(file.target, 'first edit\n'));
}
await editor.attach(input.otherId);
await editor.persist(input.files[0]!.target, snapshot(input.files[0]!.target, 'latest edit\n'));
editor.close(input.files[1]!.target);
await editor.resolveClose('discard', snapshot(input.files[1]!.target, 'discarded edit\n'));
console.log(JSON.stringify(commands));
