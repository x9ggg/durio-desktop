// 底部悬浮 RunBar（恒定 38px 单行主条 + 上浮 .du-runbar-pop 队列与追问弹层，票 181）。
import { useEffect, useRef, useState } from 'react';
import type { QueueReorderDirection, QueuedRunView } from '@durio/protocol';
import { queueItemStatusLine } from '../runView.ts';
import { Button, cx, Icon, StatusDot, Tag } from '../ui/index.ts';
import { findAutoConfirmQueueIds, type FloatingRunBarModel } from './chatStreamModel.ts';
import { RunControls, StopButton } from './ChatTurnControls.tsx';

export type FloatingRunBarProps = {
  model: FloatingRunBarModel;
  onFocusBlocking?: () => void;
  onSelectRun?: () => void;
  onReorderQueued?: (queueId: string, direction: QueueReorderDirection) => void;
  onCancelQueued?: (queueId: string) => void;
  onConfirmQueued?: (queueId: string) => void;
};

type ActiveRunBarModel = Extract<FloatingRunBarModel, { visible: true }>;

const EMPTY_QUEUED: readonly QueuedRunView[] = [];

function RunBarLead({ model }: { model: ActiveRunBarModel }) {
  if (model.state === 'paused' && !(model.run?.pause?.state === 'paused' && model.run.pause.resuming)) {
    return <Icon name="pause" size={14} className="shrink-0 text-muted" />;
  }
  return <StatusDot state={model.dotState} label={model.label} showLabel={false} />;
}

function RunBarBlockingButtons({ model, onFocusBlocking }: { model: ActiveRunBarModel; onFocusBlocking?: () => void }) {
  if (!onFocusBlocking) return null;
  return (
    <>
      {model.hasPendingApproval && (
        <Button size="sm" variant="primary" onClick={onFocusBlocking}>
          处理审批
        </Button>
      )}
      {model.hasUnsettledProcesses && (
        <Button size="sm" variant="danger" onClick={onFocusBlocking}>
          核实已退出
        </Button>
      )}
    </>
  );
}

function RunBarQueuePopover({
  queuedRuns,
  pendingFollowupCount,
  onReorder,
  onCancel,
  onConfirm,
}: {
  queuedRuns: readonly QueuedRunView[];
  pendingFollowupCount: number;
  onReorder?: (queueId: string, direction: QueueReorderDirection) => void;
  onCancel?: (queueId: string) => void;
  onConfirm?: (queueId: string) => void;
}) {
  return (
    <div role="dialog" aria-label="排队与追问详情" className="du-runbar-pop">
      {pendingFollowupCount > 0 && (
        <div className="du-runbar-qi text-xs text-muted">
          <Icon name="activity" size={13} className="shrink-0" />
          <span>当前有 {pendingFollowupCount} 条追问等待安全边界生效</span>
        </div>
      )}
      {queuedRuns.length > 0 && (
        <div className={cx(pendingFollowupCount > 0 && 'du-runbar-q')}>
          <ul aria-label="排队中的 Run" className="flex flex-col gap-0.5">
            {queuedRuns.map((item, idx) => {
              const canReorder = item.state === 'queued' && !item.needsUserConfirm;
              const canCancel = item.state !== 'dispatched' && item.state !== 'cancelled';
              return (
                <li key={item.id} data-queue-id={item.id} className="du-runbar-qi justify-between">
                  <div className="min-w-0 flex-1 py-1">
                    <div className="flex items-center gap-1.5">
                      <Tag mono>{item.workspaceLabel || item.workspaceRoot}</Tag>
                      <span className="truncate font-medium text-primary">{item.input}</span>
                    </div>
                    <p className="truncate text-[11px] text-muted">{queueItemStatusLine(item)}</p>
                  </div>
                  <div className="flex shrink-0 flex-wrap items-center gap-1">
                    {item.state === 'queued' && item.needsUserConfirm && onConfirm && (
                      <Button size="sm" variant="primary" onClick={() => onConfirm(item.id)}>
                        确认启动
                      </Button>
                    )}
                    {canReorder && onReorder && (
                      <>
                        <Button
                          size="sm"
                          variant="ghost"
                          disabled={idx === 0}
                          aria-label="上移排队项"
                          onClick={() => onReorder(item.id, 'up')}
                        >
                          上移
                        </Button>
                        <Button
                          size="sm"
                          variant="ghost"
                          disabled={idx === queuedRuns.length - 1}
                          aria-label="下移排队项"
                          onClick={() => onReorder(item.id, 'down')}
                        >
                          下移
                        </Button>
                      </>
                    )}
                    {canCancel && onCancel && (
                      <Button size="sm" variant="ghost" onClick={() => onCancel(item.id)}>
                        取消
                      </Button>
                    )}
                  </div>
                </li>
              );
            })}
          </ul>
        </div>
      )}
    </div>
  );
}

export function FloatingRunBar({
  model,
  onFocusBlocking,
  onSelectRun,
  onReorderQueued,
  onCancelQueued,
  onConfirmQueued,
}: FloatingRunBarProps) {
  const [popOpen, setPopOpen] = useState(false);
  const seenConfirmIdsRef = useRef<Set<string>>(new Set());
  const triggerRef = useRef<HTMLButtonElement>(null);

  const queuedRuns = model.visible ? model.queuedRuns : EMPTY_QUEUED;
  const pendingFollowupCount = model.visible ? model.pendingFollowupCount : 0;
  const hasPopContent = model.visible && (queuedRuns.length > 0 || pendingFollowupCount > 0);

  useEffect(() => {
    const newConfirmIds = findAutoConfirmQueueIds(queuedRuns, seenConfirmIdsRef.current);
    if (newConfirmIds.length > 0) {
      for (const id of newConfirmIds) seenConfirmIdsRef.current.add(id);
      setPopOpen(true);
    }
  }, [queuedRuns]);

  useEffect(() => {
    if (popOpen && !hasPopContent) setPopOpen(false);
  }, [popOpen, hasPopContent]);

  useEffect(() => {
    if (!popOpen) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        setPopOpen(false);
        triggerRef.current?.focus();
      }
    };
    document.addEventListener('keydown', onKeyDown);
    return () => document.removeEventListener('keydown', onKeyDown);
  }, [popOpen]);

  if (!model.visible) return null;
  const detail = model.matchedDetail;
  const primaryClick = model.hasPendingApproval || model.hasUnsettledProcesses ? onFocusBlocking : onSelectRun;
  const handleMainClick = () => {
    if (hasPopContent) {
      setPopOpen((v) => !v);
    } else {
      primaryClick?.();
    }
  };

  const countParts: string[] = [];
  if (model.occupancy) countParts.push(`并发 ${model.occupancy.active}/${model.occupancy.max}`);
  if (model.queuedRuns.length > 0) countParts.push(`排队 ${model.queuedRuns.length}`);
  if (model.pendingFollowupCount > 0) countParts.push(`追问待生效 ${model.pendingFollowupCount}`);

  return (
    <section aria-label="当前执行控制条" className={`du-runbar du-runbar-${model.state}`}>
      {popOpen && hasPopContent && (
        <RunBarQueuePopover
          queuedRuns={model.queuedRuns}
          pendingFollowupCount={model.pendingFollowupCount}
          onReorder={onReorderQueued}
          onCancel={onCancelQueued}
          onConfirm={onConfirmQueued}
        />
      )}
      <div className="du-runbar-row">
        <button
          ref={triggerRef}
          type="button"
          className="du-runbar-main"
          aria-expanded={hasPopContent ? popOpen : undefined}
          onClick={handleMainClick}
          disabled={!model.run && !hasPopContent}
        >
          <RunBarLead model={model} />
          <span className="du-runbar-t">
            <strong>{model.label}</strong>
            {model.detail ? <span className="text-muted"> · {model.detail}</span> : null}
          </span>
          {countParts.length > 0 && <span className="du-runbar-m">{countParts.join(' · ')}</span>}
          {hasPopContent && (
            <Icon name="chevron-down" size={14} className={cx('du-runbar-chev', !popOpen && 'du-flip')} />
          )}
        </button>
        <div className="du-runbar-actions">
          {model.observation && (
            <Tag tone="outline" className="border-active text-active" title={model.observation.detail}>
              {model.observation.badge}
            </Tag>
          )}
          <RunBarBlockingButtons model={model} onFocusBlocking={onFocusBlocking} />
          {model.run &&
            (detail ? (
              <RunControls key={`controls:${detail.run.id}`} run={detail.run} controls={detail.controls} compact />
            ) : (
              <RunControls key={`controls:${model.run.id}`} run={model.run} controls={[]} compact />
            ))}
          {model.run && <StopButton key={`stop:${model.run.id}`} runId={model.run.id} canStop={model.canStop} />}
        </div>
      </div>
    </section>
  );
}
