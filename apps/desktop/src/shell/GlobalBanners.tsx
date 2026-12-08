import { invoke } from '@tauri-apps/api/core';
import { useEffect, useMemo, useRef, useState } from 'react';
import type { CoreStoreCorruption, GatewayStatus, StorageFullSnapshot, StorageFullState } from '@durio/protocol';
import { describeStoreCorruption } from '../dataManagementView.ts';
import { describeGatewayObservation, type GatewayObservationBanner } from '../gatewayView.ts';
import { describeStorageFull } from '../storageFullView.ts';
import { Button, Notice, Tag } from '../ui/index.ts';

export type GlobalBannersProps = {
  readonly storeCorruption?: CoreStoreCorruption | null;
  readonly storageFull?: StorageFullState | null;
  readonly onStorageFullSnapshot?: (snapshot: StorageFullSnapshot) => void;
  readonly gatewayStatus?: GatewayStatus | null;
};

/**
 * Row 2：独立全宽全局横幅槽（位于 52px TitleBar 之下、主区之上，不挤压红绿灯）。
 * - `DevelopmentBanner` 严格仅在 `import.meta.env.DEV` 显示；
 * - `StoreCorruptionBanner` 跨全部五页常驻可见，保留运行时损坏详情与「重启并进入恢复页面」入口；
 * - `StorageFullBanner` 跨全部五页常驻可见，列出受影响卷、触发来源与「重新检测」入口（绝不自动重放旧动作）；
 * - `GatewayObservationBannerView` 在失联观测态／系统休眠中／唤醒核对中常驻可见，与「已暂停／已停止」清晰区分。
 */
export function GlobalBanners({
  storeCorruption,
  storageFull,
  onStorageFullSnapshot,
  gatewayStatus,
}: GlobalBannersProps) {
  const showDev = import.meta.env.DEV;
  const observation = describeGatewayObservation(gatewayStatus);
  if (!showDev && !storeCorruption && !storageFull && !observation) return null;
  return (
    <section className="du-shell-banners" aria-label="全局通知">
      {showDev && <DevelopmentBanner />}
      {storeCorruption && <StoreCorruptionBanner corruption={storeCorruption} />}
      {storageFull && <StorageFullBanner state={storageFull} onSnapshot={onStorageFullSnapshot} />}
      {observation && <GatewayObservationBannerView banner={observation} />}
    </section>
  );
}

function GatewayObservationBannerView({ banner }: { banner: GatewayObservationBanner }) {
  return (
    <Notice
      tone="info"
      icon="alert"
      flat
      aria-label={banner.ariaLabel}
      title={
        <span className="flex flex-wrap items-center gap-2">
          <Tag tone="outline">{banner.badge}</Tag>
          <span>{banner.title}</span>
        </span>
      }
    >
      <p className="text-xs text-body">{banner.summary}</p>
      <p className="text-xs text-muted">{banner.detail}</p>
    </Notice>
  );
}

function StorageFullBanner({
  state,
  onSnapshot,
}: {
  state: StorageFullState;
  onSnapshot?: (snapshot: StorageFullSnapshot) => void;
}) {
  const [rechecking, setRechecking] = useState(false);
  const [notice, setNotice] = useState<string>();
  const mountedRef = useRef(true);
  const inFlightRef = useRef(false);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  const banner = useMemo(() => describeStorageFull(state), [state]);

  async function handleRecheck() {
    if (rechecking || inFlightRef.current) return;
    inFlightRef.current = true;
    setRechecking(true);
    setNotice(undefined);
    try {
      const snapshot = await invoke<StorageFullSnapshot>('recheck_storage_full');
      if (!mountedRef.current) return;
      onSnapshot?.(snapshot);
      if (snapshot.state) {
        setNotice('受影响卷空间仍不足，请释放更多空间后再重新检测。');
      }
    } catch (err) {
      if (mountedRef.current) {
        setNotice(`重新检测存储空间失败：${String(err)}`);
      }
    } finally {
      inFlightRef.current = false;
      if (mountedRef.current) {
        setRechecking(false);
      }
    }
  }

  return (
    <Notice
      tone="warn"
      flat
      aria-label={banner.ariaLabel}
      title={banner.title}
      actions={
        <Button size="sm" variant="primary" disabled={rechecking} onClick={() => void handleRecheck()}>
          {rechecking ? '正在重新检测…' : '重新检测'}
        </Button>
      }
    >
      <div className="flex flex-col gap-1.5">
        <p className="text-xs text-body">{banner.summary}</p>
        <p className="text-xs text-muted">
          触发来源：{banner.sourceLabel} · {banner.detail}
        </p>
        {banner.volumes.length > 0 && (
          <ul className="list-disc space-y-0.5 rounded-md border border-line bg-subtle px-3 py-1.5 pl-7 font-mono text-xs text-body">
            {banner.volumes.map((volume) => (
              <li key={volume.key} className="break-all">
                {volume.roleLabel}（{volume.mountPoint}）· {volume.spaceText} · {volume.path}
              </li>
            ))}
          </ul>
        )}
        {notice && <p className="text-xs text-active">{notice}</p>}
      </div>
    </Notice>
  );
}

function DevelopmentBanner() {
  return (
    <Notice tone="info" flat aria-label="开发模式提示">
      开发模式 · tauri dev 未签名运行，不代表开发构建的 Keychain／TCC 行为
    </Notice>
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
    <Notice
      tone="err"
      flat
      aria-label={banner.title}
      title={banner.title}
      actions={
        <Button size="sm" variant="danger" disabled={restarting} onClick={() => void handleRestartForRecovery()}>
          {restarting ? '正在收束并重启…' : '重启并进入恢复页面'}
        </Button>
      }
    >
      <div className="flex flex-col gap-1.5">
        <p className="text-xs text-body">{banner.summary}</p>
        {banner.findings.length > 0 && (
          <ul className="list-disc space-y-0.5 rounded-md border border-line bg-subtle px-3 py-1.5 pl-7 font-mono text-xs text-err">
            {banner.findings.map((finding) => (
              <li key={finding} className="break-all">
                {finding}
              </li>
            ))}
          </ul>
        )}
        {error && <p className="text-xs text-err">{error}</p>}
      </div>
    </Notice>
  );
}
