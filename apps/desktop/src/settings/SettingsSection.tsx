import type { ReactNode, RefObject } from 'react';
import { cx } from '../ui/index.ts';

export type SettingsSectionProps = {
  readonly title?: string;
  readonly description?: string;
  readonly children: ReactNode;
  readonly id?: string;
  readonly ariaLabel?: string;
  readonly sectionRef?: RefObject<HTMLElement | null>;
  readonly className?: string;
  readonly cardClassName?: string;
};

export function SettingsSection({
  title,
  description,
  children,
  id,
  ariaLabel,
  sectionRef,
  className,
  cardClassName,
}: SettingsSectionProps) {
  return (
    <section
      ref={sectionRef}
      id={id}
      aria-label={ariaLabel ?? title}
      tabIndex={sectionRef ? -1 : undefined}
      className={cx('du-sset outline-none focus:ring-2 focus:ring-brand/40', className)}
    >
      {title && <h2 className="du-sset-t">{title}</h2>}
      {description && <p className="du-sset-desc">{description}</p>}
      <div className={cx('du-sset-card', cardClassName)}>{children}</div>
    </section>
  );
}

export type SettingRowProps = {
  readonly title: ReactNode;
  readonly description?: ReactNode;
  readonly children?: ReactNode;
  readonly className?: string;
};

export function SettingRow({ title, description, children, className }: SettingRowProps) {
  return (
    <div className={cx('du-srow', className)}>
      <div className="du-srow-text">
        <div className="du-srow-t">{title}</div>
        {description && <div className="du-srow-d">{description}</div>}
      </div>
      {children && <div className="du-srow-c">{children}</div>}
    </div>
  );
}
