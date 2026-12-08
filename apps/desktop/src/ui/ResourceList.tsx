import { useState, type ReactNode } from 'react';
import { cx } from './cx.ts';
import { Icon } from './Icon.tsx';
import { ICON_PATHS, type IconName } from './icons.ts';
import { Tag, type TagTone } from './Tag.tsx';

export type ResourceTag =
  | string
  | {
      label: string;
      tone?: TagTone;
      mono?: boolean;
    };

export type ResourceItem = {
  id: string;
  title: ReactNode;
  mono?: boolean;
  icon?: IconName | ReactNode;
  tags?: readonly ResourceTag[];
  description?: ReactNode;
  meta?: ReactNode;
  error?: ReactNode;
  control?: ReactNode;
  children?: ReactNode;
  defaultOpen?: boolean;
  off?: boolean;
};

export type ResourceListProps = {
  items: readonly ResourceItem[];
  dense?: boolean;
  empty?: ReactNode;
  footer?: ReactNode;
  className?: string;
};

function isIconName(value: unknown): value is IconName {
  return typeof value === 'string' && Object.hasOwn(ICON_PATHS, value);
}

function ResourceRow({ item }: { item: ResourceItem }) {
  const [open, setOpen] = useState(Boolean(item.defaultOpen));
  const hasChildren = Boolean(item.children);

  return (
    <div className={cx('du-res', item.off && 'du-res-off')}>
      <div className="du-res-r">
        {item.icon !== undefined && (
          <span className="du-res-ic">{isIconName(item.icon) ? <Icon name={item.icon} size={16} /> : item.icon}</span>
        )}
        <div className="du-res-text">
          <div className="du-res-t">
            {hasChildren ? (
              <button
                type="button"
                className={cx('du-res-tog', item.mono && 'du-res-mono')}
                aria-expanded={open}
                onClick={() => setOpen((prev) => !prev)}
              >
                <Icon name={open ? 'chevron-down' : 'chevron-right'} size={14} />
                <span>{item.title}</span>
              </button>
            ) : (
              <span className={item.mono ? 'du-res-mono' : undefined}>{item.title}</span>
            )}
            {item.tags?.map((tag) => {
              const t = typeof tag === 'string' ? { label: tag } : tag;
              return (
                <Tag key={t.label} tone={t.tone} mono={t.mono}>
                  {t.label}
                </Tag>
              );
            })}
          </div>
          {item.description && <div className="du-res-d">{item.description}</div>}
          {item.meta && <div className="du-res-m">{item.meta}</div>}
          {item.error && (
            <div className="du-res-err">
              <Icon name="alert" size={14} />
              <span>{item.error}</span>
            </div>
          )}
        </div>
        {item.control && <div className="du-srow-c">{item.control}</div>}
      </div>
      {hasChildren && open && <div className="du-res-kids">{item.children}</div>}
    </div>
  );
}

export function ResourceList({ items, dense = false, empty, footer, className }: ResourceListProps) {
  return (
    <div className={cx('du-reslist', dense && 'du-reslist-dense', className)}>
      {items.length === 0 ? empty : items.map((item) => <ResourceRow key={item.id} item={item} />)}
      {footer && <div className="du-res-foot">{footer}</div>}
    </div>
  );
}
