import type { ReactNode } from 'react';
import { Button } from './Button.tsx';
import { cx } from './cx.ts';
import { Icon } from './Icon.tsx';

export type CheckpointItem = {
  id: string;
  kind?: 'current' | 'checkpoint' | 'commit';
  label: string;
  meta?: ReactNode;
  active?: boolean;
  actions?: ReactNode;
};

export type CheckpointListProps = {
  items: readonly CheckpointItem[];
  label?: string;
  onCompare?: (item: CheckpointItem) => void;
  onRestore?: (item: CheckpointItem) => void;
  className?: string;
};

export function CheckpointList({ items, label = '检查点', onCompare, onRestore, className }: CheckpointListProps) {
  return (
    <ol className={cx('du-cp', className)} aria-label={label}>
      {items.map((item) => {
        const kind = item.kind ?? 'checkpoint';
        const showDefaultActions = !item.actions && kind !== 'current' && Boolean(onCompare || onRestore);
        return (
          <li
            key={item.id}
            className={cx(
              'du-cp-i',
              kind === 'current' && 'du-cp-current',
              kind === 'commit' && 'du-cp-commit',
              item.active && 'du-cp-on',
            )}
          >
            <span className="du-cp-mk" aria-hidden="true">
              {kind === 'commit' ? <Icon name="commit" size={14} /> : <i />}
            </span>
            <div className="du-cp-t">
              <div className="du-cp-l">{item.label}</div>
              {item.meta && <div className="du-cp-m">{item.meta}</div>}
            </div>
            {(item.actions || showDefaultActions) && (
              <div className="du-cp-a">
                {item.actions ?? (
                  <>
                    {onCompare && (
                      <Button size="sm" variant="ghost" onClick={() => onCompare(item)}>
                        对比
                      </Button>
                    )}
                    {onRestore && (
                      <Button size="sm" variant="ghost" onClick={() => onRestore(item)}>
                        恢复
                      </Button>
                    )}
                  </>
                )}
              </div>
            )}
          </li>
        );
      })}
    </ol>
  );
}
