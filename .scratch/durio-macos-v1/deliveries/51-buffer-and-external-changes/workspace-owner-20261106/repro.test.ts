// 票 51：外部修改／删除、监听缺口、脏缓冲三选、另存为、草稿与恢复、发送任务与宿主写入的未保存门控；
// 票 52：从文件树、快速打开与搜索结果导航，文件树中改名与删除后标签跟随。
// 宿主替身立即应答，磁盘状态与读取结果由测试设定；断言只看编辑器状态与发给宿主的请求。
import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type {
  BufferDraft,
  CheckFile,
  DiskState,
  FileContent,
  FileVersion,
  GateChoice,
  GateDecision,
  OpenedFile,
  RecoveredDraft,
  SaveAs,
  SaveAsOutcome,
  SaveFile,
  SaveOutcome,
} from '@durio/protocol';
import {
  MAX_TABS,
  compareView,
  noticeView,
  externalView,
  followEditor,
  hostGateView,
  isDirty,
  recoveryView,
  revealTarget,
  sendGateView,
  statusItems,
  syncView,
  tabsView,
  unsavedUnder,
  workspaceKey,
  type EditorState,
  type Snapshot,
} from '/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src/editorView.ts';

const v = (sha256: string, size = 3): FileVersion => ({ sha256, size });
const text = (body: string): FileContent => ({
  kind: 'text',
  text: body,
  encoding: 'utf8',
  eol: 'lf',
  mixedEol: false,
  readOnly: null,
});
const file = (target: string, version = v('aaa'), body = 'a\n'): OpenedFile => ({
  path: target,
  target,
  inWorkspace: target.replace('/ws/', ''),
  version,
  content: text(body),
});
const snap = (body: string, revision = 2): Snapshot => ({ text: body, revision, eol: 'lf' });
const present = (version: FileVersion): DiskState => ({ state: 'present', version });

/** 立即应答的宿主替身。`disk` 是核对看到的状态，`files` 是重新读取得到的文件。 */
function bench() {
  const disk = new Map<string, DiskState>();
  const files = new Map<string, OpenedFile>();
  const calls = {
    opens: [] as string[],
    asText: [] as boolean[],
    checks: [] as CheckFile[][],
    saves: [] as SaveFile[],
    saveAs: [] as SaveAs[],
    puts: [] as BufferDraft[],
    drops: [] as Array<[string, string]>,
    decisions: [] as GateDecision[],
    answers: [] as Array<[string, GateChoice]>,
    recovers: [] as string[],
  };
  const results = {
    save: (request: SaveFile): SaveOutcome | Promise<SaveOutcome> => ({
      outcome: 'saved',
      version: v(`saved:${request.text}`),
    }),
    saveAs: (request: SaveAs): SaveAsOutcome => ({
      outcome: 'saved',
      file: file(request.path.startsWith('/') ? request.path : `/ws/${request.path}`, v('new'), request.text),
    }),
    recover: async (): Promise<RecoveredDraft[]> => [],
    decision: async (): Promise<string> => `d${calls.decisions.length}`,
    put: async () => {},
    drop: async () => {},
    check: async (now: DiskState[]): Promise<DiskState[]> => now,
  };
  const states: EditorState[] = [];
  const editor = followEditor(
    {
      open: async (path, asText) => {
        calls.opens.push(path);
        calls.asText.push(asText);
        const found = files.get(path);
        return found
          ? { outcome: 'opened', file: found }
          : {
              outcome: 'notOpened',
              path,
              reason: { kind: 'unreadable', problem: { kind: 'missing', detail: 'gone' } },
            };
      },
      save: async (request) => {
        calls.saves.push(request);
        return results.save(request);
      },
      check: async (requested) => {
        calls.checks.push(requested);
        const now = requested.map((f) => disk.get(f.target) ?? present(files.get(f.target)!.version));
        return results.check(now);
      },
      saveAs: async (request) => {
        calls.saveAs.push(request);
        return results.saveAs(request);
      },
      putDraft: async (draft) => {
        calls.puts.push(draft);
        await results.put();
      },
      dropDraft: async (_workspace, target) => {
        calls.drops.push([_workspace, target]);
        await results.drop();
      },
      recover: async (workspace) => {
        calls.recovers.push(workspace);
        return results.recover();
      },
      recordDecision: async (decision) => {
        calls.decisions.push(decision);
        return results.decision();
      },
      answerGate: async (id, choice) => {
        calls.answers.push([id, choice]);
      },
    },
    (s) => states.push(s),
  );
  const last = () => states.at(-1)!;
  const tab = (key: string) => {
    const t = last().tabs.find((x) => x.key === key);
    assert.ok(t, `tab ${key} is open`);
    return t;
  };
  /** 打开 f 并让模型报告已载入（修订号 1）。 */
  const load = async (f: OpenedFile) => {
    files.set(f.path, f);
    await editor.open(f.path);
    editor.loaded(f.target, tab(f.target).generation, { revision: 1, eol: 'lf' });
  };
  /** 在 f 的缓冲上编辑一次（修订号 2）。 */
  const edit = (key: string) => editor.edited(key, 2, 'lf');
  return { editor, disk, files, calls, results, last, tab, load, edit };
}

async function attached(b = bench()) {
  await b.editor.attach('w1');
  return b;
}


test('switching Workspace keeps the original owner when persisting and discarding an existing buffer', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  await b.editor.persist('/ws/a.ts', snap('mine\n'));
  await b.editor.attach('w2');
  await b.editor.persist('/ws/a.ts', snap('mine\n'));
  b.editor.close('/ws/a.ts');
  await b.editor.resolveClose('discard', snap('mine\n'));
  await new Promise<void>((resolve) => setImmediate(resolve));
  assert.deepEqual({lastPutOwner:b.calls.puts.at(-1)?.workspaceId,drops:b.calls.drops},
    {lastPutOwner:'w1',drops:[['w1','/ws/a.ts']]},
    'the original open buffer must not be relabelled as the newly selected Workspace');
});
