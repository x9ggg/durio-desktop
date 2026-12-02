import { invoke } from '@tauri-apps/api/core';
import { useEffect, useMemo, useRef, useState } from 'react';
import type { CoreStoreCorruption } from '@durio/protocol';
import { describeStoreCorruption } from '../dataManagementView.ts';
import { Button } from '../ui/index.ts';

export type GlobalBannersProps = {
  readonly storeCorruption?: CoreStoreCorruption | null;
};

/**
 * Row 2：独立全宽全局横幅槽（位于 52px TitleBar 之下、主区之上，不挤压红绿灯）。
 * - `DevelopmentBanner` 严格仅在 `import.meta.env.DEV` 显示；
 * - `StoreCorruptionBanner` 跨全部五页常驻可见，保留运行时损坏详情与「重启并进入恢复页面」入口。
 */
export function GlobalBanners({ storeCorruption }: GlobalBannersProps) {
  const showDev = import.meta.env.DEV;
  if (!showDev && !storeCorruption) return null;
  return (
    <section className="du-shell-banners" aria-label="全局通知">
      {showDev && <DevelopmentBanner />}
      {storeCorruption && <StoreCorruptionBanner corruption={storeCorruption} />}
    </section>
  );
}

function DevelopmentBanner() {
  return (
    <div className="bg-durio px-4 py-1 text-center text-xs font-medium text-on-durio">
      开发模式 · tauri dev 未签名运行，不代表开发构建的 Keychain／TCC 行为
    </div>
  );
}

function StoreCorruptionBanner({ corruption }: { corruption: CoreStoreCorruption }) {
  const [restarting, setRestarting] = useState(false);
  const [error, setError] = useState<string>();
  const mountedRef = useRef(true);
  const inFlightRef = useRef(false);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  const banner = useMemo(() => describeStoreCorruption(corruption), [corruption]);

  async function handleRestartForRecovery() {
    if (restarting || inFlightRef.current) return;
    inFlightRef.current = true;
    setRestarting(true);
    setError(undefined);
    try {
      await invoke('restart_for_recovery');
    } catch (err) {
      if (mountedRef.current) {
        setError(`无法重启进入恢复页面：${String(err)}`);
        setRestarting(false);
      }
    } finally {
      inFlightRef.current = false;
    }
  }

  return (
    <section
      role="alert"
      aria-label={banner.title}
      className="flex flex-col gap-2 border-b-2 border-err bg-raised px-4 py-2.5"
    >
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex min-w-0 flex-col gap-0.5">
          <h2 className="text-sm font-semibold text-err">{banner.title}</h2>
          <p className="text-xs text-body">{banner.summary}</p>
        </div>
        <Button
          size="sm"
          variant="danger"
          disabled={restarting}
          onClick={() => void handleRestartForRecovery()}
          className="shrink-0"
        >
          {restarting ? '正在收束并重启…' : '重启并进入恢复页面'}
        </Button>
      </div>
      {banner.findings.length > 0 && (
        <ul className="list-disc space-y-0.5 rounded-md border border-line bg-subtle px-3 py-2 pl-7 font-mono text-xs text-err">
          {banner.findings.map((finding) => (
            <li key={finding} className="break-all">
              {finding}
            </li>
          ))}
        </ul>
      )}
      {error && <p className="text-xs text-err">{error}</p>}
    </section>
  );
}
