// 退出协调弹窗（票 172、173、176、183）：统一使用 ui/Dialog（alertdialog）+ ResourceList dense + Notice + Button。
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { useEffect, useMemo, useState } from 'react';
import { EVENT_QUIT_CHANGED, type QuitPhase, type QuitResource, type QuitView } from '@durio/protocol';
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
import {
  Button,
  Dialog,
  Notice,
  ResourceList,
  type ButtonVariant,
  type IconName,
  type ResourceItem,
  type TagTone,
} from './ui/index.ts';

const TITLE: Record<QuitPhase, string> = {
  idle: '退出 durio',
  review: '退出 durio',
  stopping: '正在停止活动',
  pending: '退出仍有未决对象',
  ready: '活动已停止',
  committing: '正在完成退出记录',
  exiting: '正在退出',
};

const RESOURCE_ICON: Record<QuitResource['kind'], IconName> = {
  run: 'play',
  queuedRun: 'clock',
  toolCall: 'terminal',
  modelAttempt: 'sparkle',
  terminal: 'terminal',
  backgroundJob: 'terminal',
  gateway: 'shield',
  supervisor: 'shield',
  recording: 'clock',
};

function quitResourceTagTone(state: QuitResource['state']): TagTone {
  if (state === 'paused') return 'brand';
  if (state === 'unresolved') return 'default';
  return 'outline';
}

function toQuitResourceItem(resource: QuitResource): ResourceItem {
  return {
    id: `${resource.kind}:${resource.id}`,
    icon: RESOURCE_ICON[resource.kind] ?? 'terminal',
    title: resource.label,
    tags: [{ label: quitResourceStateLabel(resource.state), tone: quitResourceTagTone(resource.state) }],
    description: resource.detail,
    meta: resource.workspaceRoot ? (
      <span className="font-mono text-xs text-muted">{resource.workspaceRoot}</span>
    ) : undefined,
  };
}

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
  const shown = Boolean(state.view.id);
  const phase = state.view.phase;
  const cancelable = canCancelQuit(state.view);
  const { activeResources, queuedResources } = partitionQuitResources(state.view.resources);
  const allProblems = [problem, state.problem, ...state.view.problems].filter((item): item is string => Boolean(item));

  return (
    <Dialog
      open={shown}
      role="alertdialog"
      title={TITLE[phase]}
      maxWidth={560}
      className="max-h-[85vh] overflow-y-auto"
      onClose={() => {
        if (cancelable) void client.cancel();
      }}
      footer={<QuitActions phase={phase} busy={state.busy} client={client} />}
    >
      <div className="flex flex-col gap-3">
        <p className="text-sm text-body">
          确认退出后会先冻结队列调度、取消尚未启动的排队任务，再停止各 Workspace 的运行中及已暂停 Run、终端和 Background
          Job。请逐项处理未保存的内容。
        </p>

        <QuitFiles state={editorState} client={client} disabled={state.busy} />

        {activeResources.length > 0 && (
          <div className="du-sset-card">
            <ResourceList dense items={activeResources.map(toQuitResourceItem)} />
          </div>
        )}

        {queuedResources.length > 0 && (
          <section aria-label="排队中的 Run" className="flex flex-col gap-1.5">
            <h3 className="text-xs font-medium text-primary">
              排队中的任务（{queuedResources.length} 项 · 退出时直接取消，不会启动）
            </h3>
            <div className="du-sset-card">
              <ResourceList dense items={queuedResources.map(toQuitResourceItem)} />
            </div>
          </section>
        )}

        {phase === 'pending' && (
          <Notice tone="warn">
            这些对象的结局尚未确认。返回会保留真实状态，已经停止的活动不会重新启动；选择“仍然退出”后，下次启动继续核对未决事实。
          </Notice>
        )}

        {allProblems.length > 0 && (
          <Notice tone="err">
            <div className="flex flex-col gap-1">
              {allProblems.map((error) => (
                <p key={error} className="break-all">
                  {error}
                </p>
              ))}
            </div>
          </Notice>
        )}
      </div>
    </Dialog>
  );
}

function QuitFiles({ state, client, disabled }: { state: EditorState | undefined; client: Client; disabled: boolean }) {
  if (!state) return null;
  const dirtyTabs = state.tabs.filter(isDirty);
  if (dirtyTabs.length === 0) return null;

  const items: ResourceItem[] = dirtyTabs.map((tab) => ({
    id: tab.key,
    icon: 'file',
    mono: true,
    title: tab.file.path,
    description: bufferChoiceText(state, tab),
    error: bufferProblem(tab) || undefined,
    control: (
      <>
        <Button size="sm" disabled={disabled} onClick={() => void client.choose(tab.key, 'save')}>
          保存
        </Button>
        <Button size="sm" variant="ghost" disabled={disabled} onClick={() => void client.choose(tab.key, 'discard')}>
          不保存
        </Button>
      </>
    ),
  }));

  return (
    <div className="du-sset-card">
      <ResourceList dense items={items} />
    </div>
  );
}

type QuitAction = 'cancel' | 'confirm' | 'force';
type QuitButtonSpec = {
  action: QuitAction;
  label: string;
  enabled: 'always' | 'idle' | 'never';
  variant: ButtonVariant;
};
const RETURN: QuitButtonSpec = { action: 'cancel', label: '返回应用', enabled: 'always', variant: 'ghost' };
const LOCKED_RETURN: QuitButtonSpec = { ...RETURN, enabled: 'never' };
const ACTIONS: Record<QuitPhase, QuitButtonSpec[]> = {
  idle: [],
  review: [
    { action: 'cancel', label: '取消', enabled: 'always', variant: 'ghost' },
    { action: 'confirm', label: '确认退出并停止活动', enabled: 'idle', variant: 'primary' },
  ],
  stopping: [RETURN],
  pending: [RETURN, { action: 'force', label: '仍然退出', enabled: 'idle', variant: 'danger' }],
  ready: [RETURN, { action: 'confirm', label: '完成退出', enabled: 'idle', variant: 'primary' }],
  committing: [LOCKED_RETURN],
  exiting: [LOCKED_RETURN],
};

function QuitActions({ phase, busy, client }: { phase: QuitPhase; busy: boolean; client: Client }) {
  const disabled = { always: false, idle: busy, never: true };
  return (
    <>
      {ACTIONS[phase].map((button) => (
        <Button
          key={button.action}
          variant={button.variant}
          size="sm"
          disabled={disabled[button.enabled]}
          onClick={() => void client[button.action]()}
        >
          {button.label}
        </Button>
      ))}
    </>
  );
}

function bufferChoiceText(state: EditorState, tab: Tab) {
  return quitChoice(state, tab) === 'discard' ? '已选择不保存当前内容' : '有未保存的修改';
}

function bufferProblem(tab: Tab) {
  return tab.problem ? tab.problem.text : '';
}
