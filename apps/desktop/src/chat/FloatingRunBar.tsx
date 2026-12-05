// 底部悬浮 RunBar（居中 800px，展示当前活跃/阻塞 Run、并发占用、追问排队数与持久化排队 Run 管理）。
import type { QueueReorderDirection, QueuedRunView } from '@durio/protocol';
import { queueItemStatusLine } from '../runView.ts';
import { Button, Icon, StatusDot, Tag } from '../ui/index.ts';
import type { FloatingRunBarModel } from './chatStreamModel.ts';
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

function QueuedRunsList({
  items,
  onReorder,
  onCancel,
  onConfirm,
}: {
  items: readonly QueuedRunView[];
  onReorder?: (queueId: string, direction: QueueReorderDirection) => void;
  onCancel?: (queueId: string) => void;
  onConfirm?: (queueId: string) => void;
}) {
  if (items.length === 0) return null;
  return (
    <ul
      aria-label="排队中的 Run"
      className="mt-1.5 flex max-h-36 flex-col gap-1 overflow-y-auto rounded-lg border border-line bg-raised p-1.5 text-xs shadow-composer"
    >
      {items.map((item, idx) => {
        const canReorder = item.state === 'queued' && !item.needsUserConfirm;
        const canCancel = item.state !== 'dispatched' && item.state !== 'cancelled';
        return (
          <li
            key={item.id}
            data-queue-id={item.id}
            className="flex flex-wrap items-center justify-between gap-2 rounded-md bg-subtle px-2 py-1"
          >
            <div className="min-w-0 flex-1">
              <div className="flex items-center gap-1.5">
                <Tag mono>{item.workspaceLabel || item.workspaceRoot}</Tag>
                <span className="truncate font-medium text-primary">{item.input}</span>
              </div>
              <p className="truncate text-[11px] text-muted">{queueItemStatusLine(item)}</p>
            </div>
            <div className="flex flex-wrap items-center gap-1">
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
                    disabled={idx === items.length - 1}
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
  if (!model.visible) return null;
  const detail = model.matchedDetail;
  const primaryClick = model.hasPendingApproval || model.hasUnsettledProcesses ? onFocusBlocking : onSelectRun;

  return (
    <section aria-label="当前执行控制条" className={`du-runbar du-runbar-${model.state}`}>
      <div className="du-runbar-row">
        <button type="button" className="du-runbar-main" onClick={primaryClick} disabled={!model.run}>
          <RunBarLead model={model} />
          <span className="du-runbar-t">
            <strong>{model.label}</strong>
            {model.detail ? <span className="text-muted"> · {model.detail}</span> : null}
          </span>
        </button>
        <div className="du-runbar-actions">
          {model.observation && (
            <Tag tone="outline" className="border-active text-active" title={model.observation.detail}>
              {model.observation.badge}
            </Tag>
          )}
          {model.occupancy && (
            <Tag mono title="当前并发占用 / 上限">
              并发 {model.occupancy.active}/{model.occupancy.max}
            </Tag>
          )}
          {model.pendingFollowupCount > 0 && <Tag tone="outline">追问待生效 {model.pendingFollowupCount}</Tag>}
          {model.queuedRuns.length > 0 && model.run && <Tag tone="outline">排队 {model.queuedRuns.length}</Tag>}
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
      <QueuedRunsList
        items={model.queuedRuns}
        onReorder={onReorderQueued}
        onCancel={onCancelQueued}
        onConfirm={onConfirmQueued}
      />
    </section>
  );
}
