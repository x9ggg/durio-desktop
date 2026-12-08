// 对话主流底部居中 800px 悬浮 Composer（票 165）：
// 集成目标工作目录选择、说明文件开关、下一步附件芯片、只读当前模型服务芯片（直达设置）、自然语言输入框与未保存门禁 SendGate。
import { invoke } from '@tauri-apps/api/core';
import { useCallback, useEffect, useRef, useState, type FormEvent, type KeyboardEvent, type RefObject } from 'react';
import './chat.css';
import type {
  FollowUpAcceptance,
  FollowUpSubmission,
  QueuedRunView,
  RunAcceptance,
  RunFollowUpView,
  RunReadiness,
  RunSummary,
  StopAnswer,
  TurnSubmission,
  WorkspaceView,
} from '@durio/protocol';
import { workspaceDirName } from '../projectView.ts';
import { SendGate, type Buffers } from '../RunsPanel.tsx';
import {
  acceptanceOutcome,
  canSend,
  composerTarget,
  DOT,
  isolationLine,
  readinessLine,
  submission,
  turnSubmission,
  type Submission,
} from '../runView.ts';
import {
  attachmentLabel,
  pickSelection,
  type composerTask,
  type ComposerWorkspaceSelector,
  type InstructionsToggleView,
  type NextTurn,
} from '../turnContextView.ts';
import { ActionMenu, Button, cx, Icon, IconButton, Notice, SelectChip, type ActionMenuItem } from '../ui/index.ts';
import {
  composerPlaceholderState,
  projectComposerModelChip,
  resolveComposerPrimaryButton,
  type ComposerPrimaryButtonState,
} from './chatStreamModel.ts';
import { ErrorLine } from './ChatTurnControls.tsx';

export type ComposerTaskBinding = {
  id: string | null;
  line: ReturnType<typeof composerTask>;
  reset: () => void;
};

export type ChatComposerProps = {
  readiness?: RunReadiness;
  workspace: WorkspaceView | null | undefined;
  selector: ComposerWorkspaceSelector;
  onSelectWorkspace: (workspaceId: string) => void;
  instructionsToggle: InstructionsToggleView;
  onToggleInstructions: (workspaceId: string, enabled: boolean) => void;
  buffers: Buffers;
  next: NextTurn;
  task: ComposerTaskBinding;
  activeRun?: RunSummary;
  /** 当前活跃 Run 的 Provider 已明确回报不支持运行中追问（票 173）：提交时直接呈现二选一，绝不再循环走 submit_followup。 */
  activeRunUnsupportedFollowUp?: boolean;
  onAccepted: (run: RunSummary) => void;
  onQueued?: (item: QueuedRunView) => void;
  onFollowUpAccepted?: (followup: RunFollowUpView) => void;
  onRefused: () => void;
  onOpenModelSettings: () => void;
  textareaRef?: RefObject<HTMLTextAreaElement | null>;
};

type FollowUpChoiceState = {
  kind: 'workspaceChanged' | 'providerUnsupported';
  reason: string;
  runId: string;
  requestedWorkspaceId: string;
  gateDecision?: string;
};

async function submitRun(
  submissionPayload: TurnSubmission,
): Promise<{ run?: RunSummary; queueItem?: QueuedRunView; runId?: string; taskId?: string; error?: string }> {
  try {
    const reply = await invoke<RunAcceptance>('start_run', { submission: submissionPayload });
    const outcome = acceptanceOutcome(reply);
    if (reply.kind === 'accepted') return { ...outcome, run: reply.run };
    if (reply.kind === 'queued') return { ...outcome, queueItem: reply.queueItem };
    return outcome;
  } catch (err) {
    return { error: String(err) };
  }
}

async function submitFollowUp(
  payload: FollowUpSubmission,
): Promise<{ followup?: RunFollowUpView; requiresChoice?: FollowUpChoiceState; error?: string }> {
  try {
    const reply = await invoke<FollowUpAcceptance>('submit_followup', { submission: payload });
    if (reply.kind === 'accepted') return { followup: reply.followup };
    if (reply.kind === 'requiresChoice') {
      return {
        requiresChoice: {
          kind: 'workspaceChanged',
          reason: reply.reason,
          runId: payload.runId,
          requestedWorkspaceId: reply.requestedWorkspaceId,
          gateDecision: payload.gateDecision ?? undefined,
        },
      };
    }
    if (reply.kind === 'erased') {
      return { error: `这次追问的幂等键对应的记录 ${reply.followupId} 已彻底清除，未再提交` };
    }
    return { error: `这次追问的幂等键已用于另一内容（${reply.followupId}），未受理` };
  } catch (err) {
    return { error: String(err) };
  }
}

function ComposerStatusStrip({ readiness }: { readiness: RunReadiness | undefined }) {
  const iso = isolationLine(readiness);
  const blocked = Boolean(readiness && readiness.blocked !== null);
  const isoError = iso?.tone === 'err' ? iso : null;
  if (!blocked && !isoError) return null;
  return (
    <div className="mb-2 flex flex-col gap-1 rounded-md bg-subtle px-2.5 py-1.5 text-xs text-body">
      {blocked && <p>{readinessLine(readiness)}</p>}
      {isoError && (
        <p className="flex items-start gap-2">
          <span className={`mt-1 size-2 shrink-0 rounded-full ${DOT[isoError.tone]}`} />
          <span className="break-all">{isoError.text}</span>
        </p>
      )}
    </div>
  );
}

function AttachmentChips({
  next,
  multiWorkspace,
  workspaceLabels,
}: {
  next: NextTurn;
  multiWorkspace: boolean;
  workspaceLabels: ReadonlyMap<string, string>;
}) {
  if (next.attachments.length === 0) return null;
  return (
    <ul aria-label="下一 Turn 的附件" className="du-att-row mb-1.5">
      {next.attachments.map((attachment, index) => {
        const label = attachmentLabel(attachment, multiWorkspace ? workspaceLabels : undefined);
        const wsKey = attachment.kind === 'gitConflicts' ? '' : (attachment.workspaceId ?? '');
        return (
          <li key={`${wsKey}:${label}`} className="du-att" title={label}>
            <Icon name="file" size={13} />
            <span className="du-att-l">{label}</span>
            <button type="button" aria-label={`移除 ${label}`} onClick={() => next.remove(index)} className="du-att-x">
              <Icon name="x" size={12} />
            </button>
          </li>
        );
      })}
    </ul>
  );
}

function WorkspaceChipControl({
  selector,
  target,
  shortLabel,
  onSelectWorkspace,
}: {
  selector: ComposerWorkspaceSelector;
  target: { id: string | undefined; line: string };
  shortLabel: string;
  onSelectWorkspace: (workspaceId: string) => void;
}) {
  const [open, setOpen] = useState(false);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const closeMenu = useCallback(() => setOpen(false), []);

  if (!selector.visible) {
    return (
      <span className="du-chip du-chip-readonly" title={target.line}>
        <Icon name="folder" size={14} />
        <span className="du-chip-v">{shortLabel}</span>
      </span>
    );
  }

  const items: ActionMenuItem[] = selector.options.map((opt) => ({
    id: opt.id,
    label: opt.label,
    meta: opt.available ? undefined : '不可用',
    icon: 'folder',
    selected: opt.id === target.id,
    onSelect: () => onSelectWorkspace(opt.id),
  }));

  return (
    <span className="relative inline-flex">
      <SelectChip
        icon="folder"
        label={shortLabel}
        title={target.line}
        aria-label="下一 Run 的目标工作目录"
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={(e) => {
          triggerRef.current = e.currentTarget;
          setOpen((v) => !v);
        }}
      />
      <ActionMenu
        open={open}
        onClose={closeMenu}
        label="选择目标工作目录"
        anchorRef={triggerRef}
        className="du-composer-ws-menu"
        items={items}
      />
    </span>
  );
}

function ComposerSingleBar({
  selector,
  target,
  shortWorkspaceLabel,
  onSelectWorkspace,
  instructionsToggle,
  onToggleInstructions,
  task,
  modelChip,
  primaryButton,
  onAddSelection,
  onOpenModelSettings,
  onStopActiveRun,
}: {
  selector: ComposerWorkspaceSelector;
  target: { id: string | undefined; line: string };
  shortWorkspaceLabel: string;
  onSelectWorkspace: (workspaceId: string) => void;
  instructionsToggle: InstructionsToggleView;
  onToggleInstructions: (workspaceId: string, enabled: boolean) => void;
  task: ComposerTaskBinding;
  modelChip: ReturnType<typeof projectComposerModelChip>;
  primaryButton: ComposerPrimaryButtonState;
  onAddSelection: () => void;
  onOpenModelSettings: () => void;
  onStopActiveRun: () => void;
}) {
  return (
    <div className="du-composer-bar">
      <IconButton icon="plus" size="sm" label="加入当前编辑器选区" onClick={onAddSelection} />
      <WorkspaceChipControl
        selector={selector}
        target={target}
        shortLabel={shortWorkspaceLabel}
        onSelectWorkspace={onSelectWorkspace}
      />
      {instructionsToggle.shown && instructionsToggle.workspaceId && (
        <button
          type="button"
          className={cx('du-chip', instructionsToggle.enabled && 'du-chip-active')}
          aria-pressed={instructionsToggle.enabled}
          aria-label={`为工作目录 ${instructionsToggle.label} 加载说明文件`}
          disabled={instructionsToggle.busy}
          title={`${instructionsToggle.statusText} · ${instructionsToggle.note}`}
          onClick={() => onToggleInstructions(instructionsToggle.workspaceId!, !instructionsToggle.enabled)}
        >
          <Icon name="book" size={14} />
          <span className="du-chip-v">说明文件</span>
          <span className="du-chip-l">{instructionsToggle.enabled ? '开' : '关'}</span>
        </button>
      )}
      {task.line.continuing && (
        <Button size="sm" variant="ghost" onClick={task.reset} title={task.line.line}>
          新任务
        </Button>
      )}
      <span className="du-composer-sp" />
      <SelectChip
        icon="cpu"
        label={modelChip.label}
        title={modelChip.title}
        aria-label={`当前模型服务：${modelChip.label}，点击前往设置`}
        onClick={onOpenModelSettings}
      />
      {primaryButton.mode === 'stop' ? (
        <button
          type="button"
          className="du-send du-send-stop"
          aria-label={primaryButton.ariaLabel}
          title={primaryButton.ariaLabel}
          onClick={onStopActiveRun}
        >
          <Icon name="stop" size={16} />
        </button>
      ) : (
        <button
          type="submit"
          className="du-send"
          aria-label={primaryButton.ariaLabel}
          title={primaryButton.ariaLabel}
          disabled={primaryButton.disabled}
        >
          <Icon name="arrow-up" size={16} />
        </button>
      )}
    </div>
  );
}

function FollowUpChoiceBanner({
  choice,
  onQueueNext,
  onStopAndStart,
  onDismiss,
}: {
  choice: FollowUpChoiceState | undefined;
  onQueueNext: () => void;
  onStopAndStart: () => void;
  onDismiss: () => void;
}) {
  if (!choice) return null;
  const title =
    choice.kind === 'providerUnsupported'
      ? '当前 Provider 不支持运行中追问，请选择如何继续'
      : '工作目录已变化，无法静默改绑当前进行中的 Run';
  return (
    <Notice
      tone="warn"
      title={title}
      className="mb-1.5"
      actions={
        <div className="flex flex-wrap gap-1.5">
          <Button size="sm" variant="primary" onClick={onQueueNext}>
            排作下一条 Run
          </Button>
          <Button size="sm" variant="danger" onClick={onStopAndStart}>
            先停再启新 Run
          </Button>
          <Button size="sm" variant="ghost" onClick={onDismiss}>
            取消
          </Button>
        </div>
      }
    >
      {choice.reason}
    </Notice>
  );
}

function useComposerSubmission(props: ChatComposerProps, targetId: string | undefined) {
  const { next, task, activeRun, activeRunUnsupportedFollowUp, onAccepted, onQueued, onFollowUpAccepted, onRefused } =
    props;
  const [error, setError] = useState<string>();
  const [queuedNotice, setQueuedNotice] = useState<string>();
  const [followUpChoice, setFollowUpChoice] = useState<FollowUpChoiceState>();
  const pending = useRef<Submission>(undefined);

  const sendAsNewRun = async (workspaceId: string | undefined, taskId: string | null, decision: string | undefined) => {
    const content = { workspaceId, input: next.input, taskId, attachments: next.attachments };
    const attempt = submission(pending.current, content, () => crypto.randomUUID());
    pending.current = attempt;
    const result = await submitRun(turnSubmission(workspaceId, attempt, decision));
    setError(result.error);
    if (result.run) {
      pending.current = undefined;
      setQueuedNotice(undefined);
      setFollowUpChoice(undefined);
      next.clear();
      onAccepted(result.run);
    } else if (result.queueItem) {
      pending.current = undefined;
      setFollowUpChoice(undefined);
      setQueuedNotice(result.queueItem.waitReason ?? '已加入执行队列，将在空闲时自动启动');
      next.clear();
      onQueued?.(result.queueItem);
    } else {
      onRefused();
    }
  };

  const sendAsFollowUp = async (run: RunSummary, decision: string | undefined) => {
    const workspaceId = targetId ?? run.workspaceId;
    if (activeRunUnsupportedFollowUp) {
      setError(undefined);
      setFollowUpChoice({
        kind: 'providerUnsupported',
        reason:
          '当前进行中的 Run 所属 Provider 不支持运行中追问，绝不改写在途绑定；请选择排作下一条 Run，或先停止当前 Run 再启新 Run',
        runId: run.id,
        requestedWorkspaceId: workspaceId,
        gateDecision: decision,
      });
      return;
    }
    const content = { workspaceId, input: next.input, taskId: run.taskId, attachments: next.attachments };
    const attempt = submission(pending.current, content, () => crypto.randomUUID());
    pending.current = attempt;
    const result = await submitFollowUp({
      runId: run.id,
      workspaceId,
      input: next.input,
      attachments: next.attachments,
      gateDecision: decision ?? null,
      idempotencyKey: attempt.key,
    });
    setError(result.error);
    if (result.followup) {
      pending.current = undefined;
      setFollowUpChoice(undefined);
      next.clear();
      onFollowUpAccepted?.(result.followup);
    } else if (result.requiresChoice) {
      pending.current = undefined;
      setFollowUpChoice(result.requiresChoice);
    } else {
      onRefused();
    }
  };

  const send = async (decision: string | undefined) => {
    setQueuedNotice(undefined);
    if (activeRun) {
      await sendAsFollowUp(activeRun, decision);
      return;
    }
    await sendAsNewRun(targetId, task.id, decision);
  };

  const resolveChoiceQueueNext = async () => {
    if (!followUpChoice) return;
    await sendAsNewRun(followUpChoice.requestedWorkspaceId, null, followUpChoice.gateDecision);
  };

  const resolveChoiceStopAndStart = async () => {
    if (!followUpChoice) return;
    try {
      await invoke('stop_run', { runId: followUpChoice.runId });
    } catch (e) {
      setError(String(e));
      return;
    }
    await sendAsNewRun(followUpChoice.requestedWorkspaceId, null, followUpChoice.gateDecision);
  };

  return {
    error,
    queuedNotice,
    setQueuedNotice,
    followUpChoice,
    setFollowUpChoice,
    send,
    resolveChoiceQueueNext,
    resolveChoiceStopAndStart,
  };
}

export function ChatComposer(props: ChatComposerProps) {
  const {
    readiness,
    workspace,
    selector,
    onSelectWorkspace,
    instructionsToggle,
    onToggleInstructions,
    buffers,
    next,
    task,
    activeRun,
    onOpenModelSettings,
    textareaRef,
  } = props;
  const { input, edit: setInput } = next;
  const [selectionProblem, setSelectionProblem] = useState<string>();
  const [stopError, setStopError] = useState<string>();
  const activeRunIdRef = useRef<string | null>(activeRun?.id ?? null);
  useEffect(() => {
    activeRunIdRef.current = activeRun?.id ?? null;
    setStopError(undefined);
    return () => {
      activeRunIdRef.current = null;
    };
  }, [activeRun?.id]);

  const target = composerTarget(workspace);
  const shortWorkspaceLabel = workspace
    ? (target.id ? selector.labels.get(target.id) : undefined) || workspaceDirName(target.line)
    : target.line;
  const modelChip = projectComposerModelChip(readiness);
  const sendEnabled = canSend(input, readiness, workspace);
  const placeholderState = composerPlaceholderState(Boolean(activeRun), task.line.continuing);
  const primaryButton = resolveComposerPrimaryButton({ activeRun, input, sendEnabled });
  const sub = useComposerSubmission(props, target.id);

  const handleStopActiveRun = () => {
    if (!activeRun) return;
    const runId = activeRun.id;
    setStopError(undefined);
    void invoke<StopAnswer>('stop_run', { runId }).catch((err: unknown) => {
      if (activeRunIdRef.current === runId) setStopError(String(err));
    });
  };

  const triggerSend = () => {
    if (!sendEnabled) return;
    void buffers.editor.send(sub.send, undefined, {
      targetWorkspaceId: target.id,
      attachments: next.attachments,
    });
  };

  const handleSubmit = (e: FormEvent) => {
    e.preventDefault();
    triggerSend();
  };

  const handleKeyDown = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) {
      e.preventDefault();
      triggerSend();
    }
  };

  const addSelection = () => {
    const picked = pickSelection(buffers.state, buffers.binding.selection(), selector.visible);
    setSelectionProblem(picked.problem);
    next.attach(picked.attachment);
  };

  const chooseGate = (choice: 'save' | 'diskOnly' | 'cancel') =>
    buffers.editor.resolveSend(choice, (key) => buffers.binding.snapshot(key));

  return (
    <form onSubmit={handleSubmit} aria-label="发送消息" className="du-composer">
      <SendGate buffers={buffers} choose={(choice) => void chooseGate(choice)} />
      <ComposerStatusStrip readiness={readiness} />
      <AttachmentChips next={next} multiWorkspace={selector.visible} workspaceLabels={selector.labels} />
      <textarea
        ref={textareaRef}
        rows={2}
        value={input}
        aria-label={placeholderState.ariaLabel}
        placeholder={placeholderState.placeholder}
        onChange={(e) => setInput(e.target.value)}
        onKeyDown={handleKeyDown}
      />
      <FollowUpChoiceBanner
        choice={sub.followUpChoice}
        onQueueNext={() => void sub.resolveChoiceQueueNext()}
        onStopAndStart={() => void sub.resolveChoiceStopAndStart()}
        onDismiss={() => sub.setFollowUpChoice(undefined)}
      />
      {sub.queuedNotice && (
        <Notice tone="info" className="mb-1.5" onClose={() => sub.setQueuedNotice(undefined)}>
          {sub.queuedNotice}
        </Notice>
      )}
      <ComposerSingleBar
        selector={selector}
        target={target}
        shortWorkspaceLabel={shortWorkspaceLabel}
        onSelectWorkspace={onSelectWorkspace}
        instructionsToggle={instructionsToggle}
        onToggleInstructions={onToggleInstructions}
        task={task}
        modelChip={modelChip}
        primaryButton={primaryButton}
        onAddSelection={addSelection}
        onOpenModelSettings={onOpenModelSettings}
        onStopActiveRun={handleStopActiveRun}
      />
      <ErrorLine error={selectionProblem ?? stopError ?? instructionsToggle.error ?? sub.error} />
    </form>
  );
}
