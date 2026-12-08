// 对话流与追踪详情共用的实时执行控制、越界审批与可清理内容组件（票 165）。
import { invoke } from '@tauri-apps/api/core';
import { useEffect, useMemo, useRef, useState } from 'react';
import type {
  ApprovalAnswer,
  ApprovalView,
  RunControlAnswer,
  RunControlView,
  RunSummary,
  StopAnswer,
  TaskStopReport,
  ToolCallView,
} from '@durio/protocol';
import { answerLine, canRevoke, decision, describeApproval, revokeLine, TEXT, type ToneText } from '../approvalView.ts';
import {
  controlAnswerLine,
  controlButtons,
  controlHistory,
  controlRequest,
  pauseLine,
  type ControlButton,
} from '../pauseView.ts';
import { followClearableContent, type ClearableContentState } from '../runsPanelView.ts';
import { DOT, stopAnswerLine } from '../runView.ts';
import { summarizeTaskStopReport, taskStopKindLabel } from '../taskStopView.ts';
import { Button, Notice, Tag } from '../ui/index.ts';
import './chat.css';

export function ErrorLine({ error }: { error?: string }) {
  return error ? <p className="mt-2 text-xs text-err">{error}</p> : null;
}

export function PathList({ title, lines }: { title: string; lines: string[] }) {
  if (lines.length === 0) return null;
  return (
    <div className="mt-2">
      <p className="font-medium text-primary">{title}</p>
      <ul className="font-mono text-[11px] break-all text-body">
        {lines.map((line) => (
          <li key={line}>{line}</li>
        ))}
      </ul>
    </div>
  );
}

/** 按需展开且会在内容清理后失效的原文／记录状态；`cleared` 为 true 时立即清掉并丢弃在途读取。 */
export function useClearableContent<T>(cleared: boolean) {
  const [state, setState] = useState<ClearableContentState<T>>({ value: undefined, error: undefined });
  const controller = useMemo(() => followClearableContent<T>(setState), []);
  useEffect(() => {
    controller.setCleared(cleared);
  }, [controller, cleared]);
  useEffect(() => () => controller.cancel(), [controller]);
  return {
    value: cleared ? undefined : state.value,
    error: cleared ? undefined : state.error,
    load: (read: () => Promise<T>) => void controller.load(read),
  };
}

/** 票 59：停止执行中的 Run；结果以宿主答复为准，Run 的实际状态随后从宿主重新读取。 */
export function StopButton({ runId, canStop }: { runId: string; canStop: boolean }) {
  const [reply, setReply] = useState<ToneText>({ tone: 'ok', text: '' });
  const activeRunRef = useRef<string | null>(runId);
  useEffect(() => {
    activeRunRef.current = runId;
    setReply({ tone: 'ok', text: '' });
    return () => {
      activeRunRef.current = null;
    };
  }, [runId]);
  const stop = (e: React.MouseEvent) => {
    e.stopPropagation();
    const targetRunId = runId;
    void invoke<StopAnswer>('stop_run', { runId: targetRunId })
      .then(stopAnswerLine, (err: unknown) => ({
        tone: 'err' as const,
        text: String(err),
      }))
      .then((next) => {
        if (activeRunRef.current === targetRunId) setReply(next);
      });
  };
  return (
    <span className="ml-auto flex min-w-0 max-w-full flex-wrap items-center gap-2 text-xs">
      <span className={`empty:hidden ${TEXT[reply.tone]}`}>{reply.text}</span>
      {canStop ? (
        <Button size="sm" variant="danger" icon="stop" onClick={stop}>
          停止
        </Button>
      ) : null}
    </span>
  );
}

/** 把控制请求交给宿主；返回宿主的处理结果或失败原因。 */
function sendControl(runId: string, button: ControlButton): Promise<ToneText> {
  const { command, args } = controlRequest(runId, button, () => crypto.randomUUID());
  return invoke<RunControlAnswer>(command, args).then(
    (answer) => controlAnswerLine(button.kind, answer),
    (e: unknown) => ({ tone: 'err', text: String(e) }),
  );
}

function PauseState({ run }: { run: RunSummary }) {
  const line = pauseLine(run);
  if (!line) return null;
  return (
    <>
      <p className="flex items-center gap-2 font-medium text-primary">
        <span className={`size-2 rounded-full ${DOT[line.tone]}`} />
        {line.label}
      </p>
      <p className="mt-1 text-body">{line.detail}</p>
    </>
  );
}

function CompactRunControls({
  buttons,
  reply,
  onPress,
}: {
  buttons: ControlButton[];
  reply: ToneText;
  onPress: (button: ControlButton) => void;
}) {
  return (
    <span className="flex min-w-0 max-w-full flex-wrap items-center gap-1.5 text-xs">
      {reply.text && <span className={TEXT[reply.tone]}>{reply.text}</span>}
      {buttons.map((button) => (
        <Button
          key={button.kind}
          size="sm"
          variant={button.kind === 'resume' ? 'primary' : 'ghost'}
          icon={button.kind === 'resume' ? 'play' : 'pause'}
          disabled={button.disabled}
          onClick={() => onPress(button)}
        >
          {button.label}
        </Button>
      ))}
    </span>
  );
}

function ControlHistoryList({ controls }: { controls: RunControlView[] }) {
  return (
    <ul className="mt-1 text-[11px]">
      {controlHistory(controls).map((line, i) => {
        const item = controls[i];
        const key = item ? `${item.requestedAt}:${item.kind}:${item.pauseId ?? ''}:${line.text}` : line.text;
        return (
          <li key={key} className={TEXT[line.tone]}>
            {line.text}
          </li>
        );
      })}
    </ul>
  );
}

/** 选中 Run 的暂停与继续（票 58）：宿主记录的暂停两态、可用的控制、本次答复与全部控制请求。 */
export function RunControls({
  run,
  controls,
  compact = false,
}: {
  run: RunSummary;
  controls: RunControlView[];
  compact?: boolean;
}) {
  const [reply, setReply] = useState<ToneText>({ tone: 'ok', text: '' });
  const active = useRef(true);
  useEffect(() => {
    active.current = true;
    return () => {
      active.current = false;
    };
  }, []);
  const press = (button: ControlButton) =>
    void sendControl(run.id, button).then((next) => {
      if (active.current) setReply(next);
    });
  const buttons = controlButtons(run);
  if (compact) return <CompactRunControls buttons={buttons} reply={reply} onPress={press} />;
  return (
    <div className="rounded-lg border border-line bg-subtle p-3 text-xs">
      <PauseState run={run} />
      <div className="mt-2 flex flex-wrap gap-2 empty:hidden">
        {buttons.map((button) => (
          <Button
            key={button.kind}
            size="sm"
            variant={button.kind === 'resume' ? 'primary' : 'default'}
            icon={button.kind === 'resume' ? 'play' : 'pause'}
            disabled={button.disabled}
            onClick={() => press(button)}
          >
            {button.label}
          </Button>
        ))}
      </div>
      <p className={`mt-1 empty:hidden ${TEXT[reply.tone]}`}>{reply.text}</p>
      <ControlHistoryList controls={controls} />
    </div>
  );
}

/** 票 174：任务级停止与「停止任务及全部关联后台资源」，展示逐项结构化报告与关联后台作业清单。 */
export function TaskStopControls({ taskId }: { taskId: string }) {
  const [busy, setBusy] = useState(false);
  const [report, setReport] = useState<TaskStopReport>();
  const [error, setError] = useState<string>();
  const activeTaskRef = useRef<string | null>(taskId);

  useEffect(() => {
    activeTaskRef.current = taskId;
    setBusy(false);
    setReport(undefined);
    setError(undefined);
    return () => {
      activeTaskRef.current = null;
    };
  }, [taskId]);

  const stopTask = (includeBackgroundJobs: boolean) => {
    const targetTaskId = taskId;
    setBusy(true);
    setError(undefined);
    void invoke<TaskStopReport>('stop_task', { taskId: targetTaskId, includeBackgroundJobs }).then(
      (next) => {
        if (activeTaskRef.current !== targetTaskId) return;
        setBusy(false);
        setReport(next);
      },
      (err: unknown) => {
        if (activeTaskRef.current !== targetTaskId) return;
        setBusy(false);
        setError(String(err));
      },
    );
  };

  const summary = report ? summarizeTaskStopReport(report) : undefined;

  return (
    <div className="rounded-lg border border-line bg-subtle p-3 text-xs">
      <div className="flex flex-wrap gap-2">
        <Button
          size="sm"
          variant="danger"
          icon="stop"
          aria-label="停止当前任务"
          disabled={busy}
          onClick={() => stopTask(false)}
        >
          停止任务
        </Button>
        <Button
          size="sm"
          variant="danger"
          icon="stop"
          aria-label="停止任务及全部关联后台资源"
          disabled={busy}
          onClick={() => stopTask(true)}
        >
          停止任务及全部关联后台资源
        </Button>
      </div>
      <ErrorLine error={error} />
      {summary && (
        <div className="mt-2 flex flex-col gap-1.5">
          <p className={`font-medium ${TEXT[summary.tone]}`}>{summary.headline}</p>
          {summary.sections.map((section) => (
            <div key={section.key} className="rounded border border-line bg-raised px-2 py-1.5">
              <p className={`font-medium ${TEXT[section.tone]}`}>
                {section.title}（{section.items.length}）
              </p>
              <ul className="mt-1 flex flex-col gap-0.5 text-[11px] text-muted">
                {section.items.map((item) => (
                  <li key={`${section.key}:${item.kind}:${item.id}`}>
                    [{taskStopKindLabel(item.kind)}] {item.label}：{item.reason}
                  </li>
                ))}
              </ul>
            </div>
          ))}
          {summary.associatedJobs.length > 0 && (
            <div className="rounded border border-line bg-raised px-2 py-1.5">
              <p className="font-medium text-primary">关联后台作业清单（{summary.associatedJobs.length}）</p>
              <ul className="mt-1 flex flex-col gap-0.5 text-[11px] text-muted">
                {summary.associatedJobs.map((job) => (
                  <li key={job.jobId}>
                    {job.command} · {job.workspaceLabel} · {job.stateLabel} · {job.accessBadge}
                  </li>
                ))}
              </ul>
            </div>
          )}
        </div>
      )}
    </div>
  );
}

function sendAnswer(approvalId: string, kind: 'approve' | 'deny', save: boolean): Promise<ToneText> {
  return invoke<ApprovalAnswer>('answer_approval', { approvalId, decision: decision(kind, save) }).then(
    answerLine,
    (e: unknown) => ({ tone: 'err', text: String(e) }),
  );
}

/** 一次越界审批（票 57 / 票 181）：待确认对齐 .du-perm；已结束/失效转为不可操作 .du-notice。 */
export function ApprovalCard({
  approval,
  tools,
  run,
}: {
  approval: ApprovalView;
  tools: ToolCallView[];
  run: RunSummary;
}) {
  const shown = describeApproval(approval, tools, run.contentClearedAt !== null);
  const [reply, setReply] = useState<ToneText>({ tone: 'ok', text: '' });
  const answer = (kind: 'approve' | 'deny', save: boolean) => void sendAnswer(approval.id, kind, save).then(setReply);
  const revoke = () =>
    void invoke<ApprovalAnswer>('revoke_approval', { approvalId: approval.id })
      .then(revokeLine, (e: unknown) => ({ tone: 'err' as const, text: String(e) }))
      .then(setReply);

  const commandFact = shown.facts.find(([k]) => k === '命令')?.[1];
  const detailFacts = shown.facts.filter(([k]) => k !== '命令');
  const revocable = canRevoke(approval, run.status);

  if (!shown.open) {
    const noticeTone = shown.tone === 'err' ? 'err' : shown.tone === 'ok' ? 'ok' : 'info';
    return (
      <Notice
        tone={noticeTone}
        aria-label={`越界审批：${shown.label}`}
        title={shown.label}
        actions={
          revocable ? (
            <Button size="sm" variant="danger" onClick={revoke}>
              撤销批准（依赖它的在途命令会被停止）
            </Button>
          ) : undefined
        }
      >
        {shown.resources.length > 0 && <p className="font-mono text-[11px] break-all">{shown.resources.join('；')}</p>}
        <p className="mt-0.5 text-muted">{shown.purpose}</p>
        {reply.text && <p className={`mt-1 ${TEXT[reply.tone]}`}>{reply.text}</p>}
      </Notice>
    );
  }

  return (
    <section data-approval-open={shown.open} aria-label={`越界审批：${shown.label}`} className="du-perm">
      <div className="du-perm-h">
        <Tag tone="outline">{shown.savable ? '越界访问' : '保留为后台作业'}</Tag>
        <span className="du-perm-who">在等你确认</span>
      </div>
      <div className="du-perm-b">
        <div className="du-perm-t">{shown.label}</div>
        {commandFact && <pre className="du-perm-cmd">{commandFact}</pre>}
        <p className="du-perm-r">{shown.purpose}</p>
        {shown.resources.length > 0 && (
          <div className="du-perm-d">
            <b>需要批准的资源（实际路径）</b>
            <ul className="mt-0.5 font-mono text-[11px] break-all">
              {shown.resources.map((line) => (
                <li key={line}>{line}</li>
              ))}
            </ul>
          </div>
        )}
        <div className="du-perm-d">
          {detailFacts.map(([k, v]) => (
            <div key={k}>
              <b>{k}：</b>
              <span>{v}</span>
            </div>
          ))}
        </div>
        {reply.text && <p className={`mt-1 text-xs ${TEXT[reply.tone]}`}>{reply.text}</p>}
      </div>
      <div className="du-perm-f du-perm-f-wrap">
        <Button size="sm" variant="ghost" onClick={() => answer('deny', false)}>
          拒绝
        </Button>
        {shown.savable && (
          <Button size="sm" onClick={() => answer('approve', true)}>
            允许并保存本工作目录规则
          </Button>
        )}
        <Button size="sm" variant="primary" onClick={() => answer('approve', false)}>
          允许一次
        </Button>
      </div>
    </section>
  );
}
