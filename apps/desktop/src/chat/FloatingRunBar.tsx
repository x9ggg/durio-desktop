// 底部悬浮 RunBar（居中 800px，仅在当前会话或目标目录存在活跃/阻塞 Run 时浮现，绝不虚构多轮排队列表）。
import { Button, Icon, StatusDot } from '../ui/index.ts';
import type { FloatingRunBarModel } from './chatStreamModel.ts';
import { RunControls, StopButton } from './ChatTurnControls.tsx';

export type FloatingRunBarProps = {
  model: FloatingRunBarModel;
  onFocusBlocking?: () => void;
  onSelectRun?: () => void;
};

type ActiveRunBarModel = Extract<FloatingRunBarModel, { visible: true }>;

function RunBarLead({ model }: { model: ActiveRunBarModel }) {
  if (model.state === 'paused' && !(model.run.pause?.state === 'paused' && model.run.pause.resuming)) {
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

export function FloatingRunBar({ model, onFocusBlocking, onSelectRun }: FloatingRunBarProps) {
  if (!model.visible) return null;
  const detail = model.matchedDetail;
  const primaryClick = model.hasPendingApproval || model.hasUnsettledProcesses ? onFocusBlocking : onSelectRun;

  return (
    <section aria-label="当前执行控制条" className={`du-runbar du-runbar-${model.state}`}>
      <div className="du-runbar-row">
        <button type="button" className="du-runbar-main" onClick={primaryClick}>
          <RunBarLead model={model} />
          <span className="du-runbar-t">
            <strong>{model.label}</strong>
            {model.detail ? <span className="text-muted"> · {model.detail}</span> : null}
          </span>
        </button>
        <div className="du-runbar-actions">
          <RunBarBlockingButtons model={model} onFocusBlocking={onFocusBlocking} />
          {detail ? (
            <RunControls key={detail.run.id} run={detail.run} controls={detail.controls} compact />
          ) : (
            <RunControls key={model.run.id} run={model.run} controls={[]} compact />
          )}
          <StopButton key={model.run.id} runId={model.run.id} canStop={model.canStop} />
        </div>
      </div>
    </section>
  );
}
