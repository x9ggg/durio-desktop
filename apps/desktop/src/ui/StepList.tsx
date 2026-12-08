import type { ReactNode } from 'react';
import { cx } from './cx.ts';
import { Icon } from './Icon.tsx';
import type { IconName } from './icons.ts';

export type StepKind = 'think' | 'read' | 'write' | 'edit' | 'bash' | 'tool';

export type StepItem = {
  id?: string;
  kind: StepKind;
  label: string;
  target?: string;
  state?: 'done' | 'running' | 'failed';
  duration?: string;
  badge?: ReactNode;
};

export type StepListProps = {
  steps: readonly StepItem[];
  summary?: ReactNode;
  onOpenTrace?: () => void;
  openTraceLabel?: string;
  className?: string;
};

const STEP_ICONS: Record<StepKind, IconName> = {
  think: 'sparkle',
  read: 'file',
  write: 'file',
  edit: 'pencil',
  bash: 'terminal',
  tool: 'braces',
};

export function StepList({ steps, summary, onOpenTrace, openTraceLabel = '查看完整追踪', className }: StepListProps) {
  return (
    <div className={cx('du-steps', className)}>
      {summary && <div className="du-sum">{summary}</div>}
      {steps.map((step, idx) => (
        <div key={step.id ?? `${step.kind}-${idx}`} className={cx('du-step', `du-step-${step.kind}`)}>
          <Icon name={STEP_ICONS[step.kind]} size={14} />
          <span className="du-step-l">
            {step.label}
            {step.target && (
              <>
                {' '}
                <span className="du-step-x">{step.target}</span>
              </>
            )}
          </span>
          <span className="du-step-t">
            {step.state === 'running' ? (
              <span className="du-tool-run">
                <span className="du-dot" aria-hidden="true" />
                运行中
              </span>
            ) : step.state === 'failed' ? (
              <span className="du-fail">
                <Icon name="x" size={12} />
                {step.duration ? (
                  <>
                    <span className="du-vh">失败 </span>
                    {step.duration}
                  </>
                ) : (
                  ' 失败'
                )}
              </span>
            ) : (
              (step.badge ?? step.duration)
            )}
          </span>
        </div>
      ))}
      {onOpenTrace && (
        <button type="button" className="du-step-link" onClick={onOpenTrace}>
          <Icon name="chart" size={14} />
          {openTraceLabel}
        </button>
      )}
    </div>
  );
}
