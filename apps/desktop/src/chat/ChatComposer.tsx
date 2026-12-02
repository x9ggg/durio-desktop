// 对话主流底部居中 800px 悬浮 Composer（票 165）：
// 集成目标工作目录选择、说明文件开关、下一步附件芯片、只读当前模型服务芯片（直达设置）、自然语言输入框与未保存门禁 SendGate。
import { invoke } from '@tauri-apps/api/core';
import { useRef, useState, type FormEvent, type KeyboardEvent, type RefObject } from 'react';
import type { RunAcceptance, RunReadiness, RunSummary, TurnSubmission, WorkspaceView } from '@durio/protocol';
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
import { Button, Icon, SelectChip } from '../ui/index.ts';
import { projectComposerModelChip } from './chatStreamModel.ts';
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
  onAccepted: (run: RunSummary) => void;
  onRefused: () => void;
  onOpenModelSettings: () => void;
  textareaRef?: RefObject<HTMLTextAreaElement | null>;
};

async function submitRun(
  submissionPayload: TurnSubmission,
): Promise<{ run?: RunSummary; runId?: string; taskId?: string; error?: string }> {
  try {
    const reply = await invoke<RunAcceptance>('start_run', { submission: submissionPayload });
    const outcome = acceptanceOutcome(reply);
    return reply.kind === 'accepted' ? { ...outcome, run: reply.run } : outcome;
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

function ComposerWorkspaceBar({
  selector,
  target,
  onSelectWorkspace,
  instructionsToggle,
  onToggleInstructions,
}: {
  selector: ComposerWorkspaceSelector;
  target: { id: string | undefined; line: string };
  onSelectWorkspace: (workspaceId: string) => void;
  instructionsToggle: InstructionsToggleView;
  onToggleInstructions: (workspaceId: string, enabled: boolean) => void;
}) {
  return (
    <div className="mb-1.5 flex flex-wrap items-center gap-2 text-xs text-muted">
      {selector.visible ? (
        <label className="flex items-center gap-1.5 text-body">
          <Icon name="folder" size={13} />
          <span className="sr-only">目标工作目录</span>
          <select
            aria-label="下一 Run 的目标工作目录"
            value={target.id ?? ''}
            onChange={(e) => onSelectWorkspace(e.target.value)}
            className="rounded-md border border-line bg-base px-2 py-0.5 font-mono text-xs text-primary"
          >
            {selector.options.map((opt) => (
              <option key={opt.id} value={opt.id}>
                {opt.label}
                {opt.available ? '' : '（不可用）'}
              </option>
            ))}
          </select>
        </label>
      ) : (
        <span className="flex items-center gap-1 font-mono text-[11px] break-all">
          <Icon name="folder" size={13} />
          {target.line}
        </span>
      )}
      {instructionsToggle.shown && instructionsToggle.workspaceId && (
        <label
          className="flex items-center gap-1.5 rounded-md bg-subtle px-2 py-0.5 text-[11px] text-body"
          title={`${instructionsToggle.statusText} · ${instructionsToggle.note}`}
        >
          <input
            type="checkbox"
            aria-label={`为工作目录 ${instructionsToggle.label} 加载说明文件`}
            checked={instructionsToggle.enabled}
            disabled={instructionsToggle.busy}
            onChange={(e) => onToggleInstructions(instructionsToggle.workspaceId!, e.target.checked)}
          />
          <span>说明文件</span>
        </label>
      )}
      <ErrorLine error={instructionsToggle.error} />
    </div>
  );
}

function ComposerActionBar({
  task,
  modelChip,
  hasDraft,
  sendEnabled,
  onAddSelection,
  onOpenModelSettings,
  onClear,
}: {
  task: ComposerTaskBinding;
  modelChip: ReturnType<typeof projectComposerModelChip>;
  hasDraft: boolean;
  sendEnabled: boolean;
  onAddSelection: () => void;
  onOpenModelSettings: () => void;
  onClear: () => void;
}) {
  return (
    <div className="du-composer-bar">
      <Button size="sm" variant="ghost" icon="plus" onClick={onAddSelection}>
        加入选区
      </Button>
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
      {hasDraft && (
        <Button size="sm" variant="ghost" onClick={onClear}>
          清空
        </Button>
      )}
      <Button type="submit" size="sm" variant="primary" icon="arrow-up" disabled={!sendEnabled}>
        发送
      </Button>
    </div>
  );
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
    onOpenModelSettings,
    textareaRef,
  } = props;
  const { input, edit: setInput } = next;
  const [error, setError] = useState<string>();
  const [selectionProblem, setSelectionProblem] = useState<string>();
  const pending = useRef<Submission>(undefined);
  const target = composerTarget(workspace);
  const modelChip = projectComposerModelChip(readiness);
  const sendEnabled = canSend(input, readiness, workspace);

  const send = async (decision: string | undefined) => {
    const content = { workspaceId: target.id, input, taskId: task.id, attachments: next.attachments };
    const attempt = submission(pending.current, content, () => crypto.randomUUID());
    pending.current = attempt;
    const result = await submitRun(turnSubmission(target.id, attempt, decision));
    setError(result.error);
    if (result.run) {
      pending.current = undefined;
      next.clear();
      props.onAccepted(result.run);
    } else {
      props.onRefused();
    }
  };

  const triggerSend = () => {
    if (!sendEnabled) return;
    void buffers.editor.send(send, undefined, {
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
      <ComposerWorkspaceBar
        selector={selector}
        target={target}
        onSelectWorkspace={onSelectWorkspace}
        instructionsToggle={instructionsToggle}
        onToggleInstructions={onToggleInstructions}
      />
      <AttachmentChips next={next} multiWorkspace={selector.visible} workspaceLabels={selector.labels} />
      <textarea
        ref={textareaRef}
        rows={2}
        value={input}
        aria-label="对 Pi 说一句话"
        placeholder="对 Pi 说一句话"
        onChange={(e) => setInput(e.target.value)}
        onKeyDown={handleKeyDown}
      />
      <ComposerActionBar
        task={task}
        modelChip={modelChip}
        hasDraft={input.length > 0 || next.attachments.length > 0}
        sendEnabled={sendEnabled}
        onAddSelection={addSelection}
        onOpenModelSettings={onOpenModelSettings}
        onClear={next.clear}
      />
      <ErrorLine error={selectionProblem ?? error} />
    </form>
  );
}
