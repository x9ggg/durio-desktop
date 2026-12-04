import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { useEffect, useMemo, useRef, useState } from 'react';
import { EVENT_QUIT_CHANGED, type QuitPhase, type QuitView } from '@durio/protocol';
import { isDirty, quitChoice, type Editor, type EditorState, type Tab } from './editorView.ts';
import type { MonacoBinding } from './monacoBinding.ts';
import {
  canCancelQuit,
  followQuit,
  idleQuitState,
  partitionQuitResources,
  quitResourceStateLabel,
  type QuitBuffers,
  type QuitClientState,
} from './quitController.ts';

const BUTTON = 'rounded-md border border-line px-3 py-1.5 text-sm disabled:opacity-50';
const TITLE: Record<QuitPhase, string> = {
  idle: '退出 durio',
  review: '退出 durio',
  stopping: '正在停止活动',
  pending: '退出仍有未决对象',
  ready: '活动已停止',
  committing: '正在完成退出记录',
  exiting: '正在退出',
};

type QuitEditor = {
  state: EditorState;
  editor: Editor;
  binding: MonacoBinding;
};

const NO_BUFFERS: QuitBuffers = {
  begin() {},
  cancel() {},
  choose: async () => false,
  protect: async () => true,
  discards: () => [],
  resume() {},
};

export function QuitPanel({
  state: editorState,
  editor,
  binding,
}: QuitEditor | { state?: never; editor?: never; binding?: never }) {
  const [state, setState] = useState(idleQuitState);
  const [problem, setProblem] = useState<string>();
  const client = useMemo(
    () =>
      followQuit(
        {
          read: () => invoke<QuitView>('quit_view'),
          confirm: (id) => invoke<QuitView>('confirm_quit', { id }),
          finish: (id, discards) => invoke<QuitView>('finish_quit', { id, discards }),
          force: (id, discards) => invoke<QuitView>('force_quit', { id, discards }),
          cancel: (id) => invoke<QuitView>('cancel_quit', { id }),
        },
        editor
          ? {
              begin: editor.beginQuit,
              cancel: editor.cancelQuit,
              choose: (id, key, choice) => editor.chooseQuit(id, key, choice, binding.snapshot(key)),
              protect: (id) => binding.protectQuit(id),
              discards: (id) => binding.quitDiscards(id),
              resume: () => binding.resume(),
            }
          : NO_BUFFERS,
        setState,
      ),
    [editor, binding],
  );
  useEffect(() => {
    const subscription = listen<QuitView>(EVENT_QUIT_CHANGED, ({ payload }) => client.show(payload));
    void subscription.then(() => client.refresh()).catch((error: unknown) => setProblem(String(error)));
    return () => {
      void subscription.then(
        (unlisten) => unlisten(),
        () => {},
      );
    };
  }, [client]);
  return <QuitDialog state={state} problem={problem} editorState={editorState} client={client} />;
}

type Client = ReturnType<typeof followQuit>;

function QuitDialog({
  state,
  problem,
  editorState,
  client,
}: {
  state: QuitClientState;
  problem: string | undefined;
  editorState: EditorState | undefined;
  client: Client;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const shown = !!state.view.id;
  useEffect(() => {
    synchronizeDialog(dialog.current!, shown);
  }, [shown]);
  const phase = state.view.phase;
  const cancelable = canCancelQuit(state.view);
  const { activeResources, queuedResources } = partitionQuitResources(state.view.resources);
  return (
    <dialog
      ref={dialog}
      aria-labelledby="quit-title"
      className="m-auto max-h-[85vh] w-[560px] overflow-y-auto rounded-xl border border-line bg-raised p-5 text-body backdrop:bg-black/30"
      onCancel={(event) => {
        event.preventDefault();
        if (cancelable) void client.cancel();
      }}
    >
      <h2 id="quit-title" className="text-base font-semibold text-primary">
        {TITLE[phase]}
      </h2>
      <p className="mt-2 text-sm">
        确认退出后会先冻结队列调度、取消尚未启动的排队任务，再停止各 Workspace 的运行中及已暂停 Run、终端和 Background
        Job。请逐项处理未保存的内容。
      </p>
      <QuitFiles state={editorState} client={client} disabled={state.busy} />
      {activeResources.length > 0 && (
        <ul className="mt-3 flex flex-col gap-2 text-sm">
          {activeResources.map((resource) => (
            <li key={`${resource.kind}:${resource.id}`} className="rounded-md bg-subtle p-2">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <p className="break-all font-medium text-primary">{resource.label}</p>
                <span
                  className={
                    resource.state === 'paused'
                      ? 'rounded border border-line px-1.5 py-0.5 text-[11px] font-medium text-active'
                      : 'rounded border border-line px-1.5 py-0.5 text-[11px] text-muted'
                  }
                >
                  {quitResourceStateLabel(resource.state)}
                </span>
              </div>
              <p className="break-all text-xs text-muted">{resource.workspaceRoot}</p>
              <p className="break-words">{resource.detail}</p>
            </li>
          ))}
        </ul>
      )}
      {queuedResources.length > 0 && (
        <section aria-label="排队中的 Run" className="mt-3 rounded-md border border-line p-2.5">
          <h3 className="text-xs font-medium text-primary">
            排队中的任务（{queuedResources.length} 项 · 退出时直接取消，不会启动）
          </h3>
          <ul className="mt-2 flex flex-col gap-1.5 text-sm">
            {queuedResources.map((resource) => (
              <li key={`${resource.kind}:${resource.id}`} className="rounded bg-subtle p-2">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <p className="break-all font-medium text-primary">{resource.label}</p>
                  <span className="rounded border border-line px-1.5 py-0.5 text-[11px] text-muted">
                    {quitResourceStateLabel(resource.state)}
                  </span>
                </div>
                <p className="break-all text-xs text-muted">{resource.workspaceRoot}</p>
                <p className="break-words text-xs text-muted">{resource.detail}</p>
              </li>
            ))}
          </ul>
        </section>
      )}
      <PendingNote phase={phase} />
      <div role="alert" className="mt-3 text-sm text-err">
        <p>{problem}</p>
        <p>{state.problem}</p>
        {state.view.problems.map((error) => (
          <p key={error}>{error}</p>
        ))}
      </div>
      <QuitActions phase={phase} busy={state.busy} client={client} />
    </dialog>
  );
}

function QuitFiles({ state, client, disabled }: { state: EditorState | undefined; client: Client; disabled: boolean }) {
  if (!state) return null;
  return (
    <ul className="mt-3 flex flex-col gap-2">
      {state.tabs.filter(isDirty).map((tab) => (
        <QuitBuffer key={tab.key} tab={tab} state={state} client={client} disabled={disabled} />
      ))}
    </ul>
  );
}

function synchronizeDialog(element: HTMLDialogElement, shown: boolean) {
  if (element.open !== shown) setDialogShown(element, shown);
}

function setDialogShown(element: HTMLDialogElement, shown: boolean) {
  return shown ? element.showModal() : element.close();
}

function PendingNote({ phase }: { phase: QuitPhase }) {
  if (phase !== 'pending') return null;
  return (
    <p className="mt-3 text-sm text-active">
      这些对象的结局尚未确认。返回会保留真实状态，已经停止的活动不会重新启动；选择“仍然退出”后，下次启动继续核对未决事实。
    </p>
  );
}

type QuitAction = 'cancel' | 'confirm' | 'force';
type Button = { action: QuitAction; label: string; enabled: 'always' | 'idle' | 'never' };
const RETURN: Button = { action: 'cancel', label: '返回应用', enabled: 'always' };
const LOCKED_RETURN: Button = { ...RETURN, enabled: 'never' };
const ACTIONS: Record<QuitPhase, Button[]> = {
  idle: [],
  review: [
    { action: 'cancel', label: '取消', enabled: 'always' },
    { action: 'confirm', label: '确认退出并停止活动', enabled: 'idle' },
  ],
  stopping: [RETURN],
  pending: [RETURN, { action: 'force', label: '仍然退出', enabled: 'idle' }],
  ready: [RETURN, { action: 'confirm', label: '完成退出', enabled: 'idle' }],
  committing: [LOCKED_RETURN],
  exiting: [LOCKED_RETURN],
};

function QuitActions({ phase, busy, client }: { phase: QuitPhase; busy: boolean; client: Client }) {
  const disabled = { always: false, idle: busy, never: true };
  return (
    <div className="mt-4 flex justify-end gap-2">
      {ACTIONS[phase].map((button) => (
        <button
          key={button.action}
          type="button"
          className={BUTTON}
          disabled={disabled[button.enabled]}
          onClick={() => void client[button.action]()}
          autoFocus={button.action === 'cancel'}
        >
          {button.label}
        </button>
      ))}
    </div>
  );
}

function QuitBuffer({
  tab,
  state,
  client,
  disabled,
}: {
  tab: Tab;
  state: EditorState;
  client: Client;
  disabled: boolean;
}) {
  return (
    <li className="rounded-md border border-line p-2 text-sm">
      <p className="break-all text-primary">{tab.file.path}</p>
      <p className="text-xs text-muted">{bufferChoiceText(state, tab)}</p>
      <p className="text-xs text-err">{bufferProblem(tab)}</p>
      <div className="mt-2 flex gap-2">
        <button
          type="button"
          className={BUTTON}
          disabled={disabled}
          onClick={() => void client.choose(tab.key, 'save')}
        >
          保存
        </button>
        <button
          type="button"
          className={BUTTON}
          disabled={disabled}
          onClick={() => void client.choose(tab.key, 'discard')}
        >
          不保存
        </button>
      </div>
    </li>
  );
}

function bufferChoiceText(state: EditorState, tab: Tab) {
  return quitChoice(state, tab) === 'discard' ? '已选择不保存当前内容' : '有未保存的修改';
}

function bufferProblem(tab: Tab) {
  return tab.problem ? tab.problem.text : '';
}
