import type { ReactNode } from 'react';
import { cx } from './cx.ts';
import { Icon } from './Icon.tsx';
import type { IconName } from './icons.ts';

export type EventLineTone = 'ok' | 'err' | 'active' | 'brand';

export type EventLineAction = {
  label: string;
  onClick: () => void;
};

export type EventLineProps = {
  icon?: IconName;
  tone?: EventLineTone;
  children: ReactNode;
  actions?: readonly EventLineAction[];
  className?: string;
};

export function EventLine({ icon, tone, children, actions, className }: EventLineProps) {
  return (
    <div className={cx('du-event', tone && `du-event-${tone}`, className)}>
      {icon && <Icon name={icon} size={14} />}
      <span className="du-event-t">{children}</span>
      {actions?.map((action) => (
        <button key={action.label} type="button" className="du-event-a" onClick={action.onClick}>
          {action.label}
        </button>
      ))}
    </div>
  );
}
