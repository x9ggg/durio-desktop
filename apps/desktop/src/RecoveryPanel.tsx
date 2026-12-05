import { invoke } from '@tauri-apps/api/core';
import { useEffect, useMemo, useState, type FormEvent } from 'react';
import type { ProcessRecovery } from '@durio/protocol';
import { latestOnly } from './runView.ts';
import { shownCommand } from './contentCleanupView.ts';
import { releaseCard, releaseLines, releaseRequest, savingLabel } from './recoveryReleaseView.ts';

/** 72-A：Run 详情中的遗留 writer；查询和确认都由宿主针对持久对象核对。 */
export function RecoveryPanel({ runId, revision }: { runId: string; revision: number }) {
  const [items, setItems] = useState<ProcessRecovery[]>([]);
  const [error, setError] = useState('');
  const read = useMemo(() => latestOnly<ProcessRecovery[]>(), []);
  useEffect(() => {
    void read(() => invoke<ProcessRecovery[]>('process_recoveries', { runId }), setItems).catch((e: unknown) =>
      setError(String(e)),
    );
  }, [runId, revision, read]);
  return (
    <div className="flex flex-col gap-2">
      {items
        .filter((item) => item.runId === runId)
        .map((item) => (
          <RecoveryCard
            key={item.id}
            item={item}
            onConfirmed={(updated) => setItems((current) => current.map((c) => (c.id === updated.id ? updated : c)))}
          />
        ))}
      <p className="text-xs text-err empty:hidden">{error}</p>
    </div>
  );
}

/** 票 176：无来源 Run 或 PID 复用无法核实的独立后台作业逐实例人工释放入口。 */
export function InstanceRecoveryPanel({ instanceId, revision }: { instanceId: string; revision: number }) {
  const [item, setItem] = useState<ProcessRecovery | null>(null);
  const [error, setError] = useState('');
  const read = useMemo(() => latestOnly<ProcessRecovery | null>(), []);
  useEffect(() => {
    void read(() => invoke<ProcessRecovery | null>('instance_process_recovery', { instanceId }), setItem).catch(
      (e: unknown) => setError(String(e)),
    );
  }, [instanceId, revision, read]);
  if (!item && !error) return null;
  return (
    <div className="flex flex-col gap-2">
      {item && <RecoveryCard item={item} onConfirmed={setItem} />}
      <p className="text-xs text-err empty:hidden">{error}</p>
    </div>
  );
}

function RecoveryCard({ item, onConfirmed }: { item: ProcessRecovery; onConfirmed: (item: ProcessRecovery) => void }) {
  const [opened, setOpened] = useState(false);
  const view = releaseCard(item, opened);
  return (
    <section className="rounded-md border border-line bg-subtle p-3 text-xs">
      <h4 className="font-medium text-primary">遗留进程 · {view.title}</h4>
      <p className="mt-1 font-mono break-all text-body">命令：{shownCommand(item.command)}</p>
      <p className="font-mono break-all text-body">工作目录：{item.workspaceRoot}</p>
      <p className="font-mono break-all text-muted">{view.subject}</p>
      {releaseLines(item).map((line) => (
        <p key={line} className="mt-1 break-all text-muted">
          {line}
        </p>
      ))}
      <p className="mt-1 text-muted">
        线索来自原命令登记与原进程组历史记录，不证明成员的工作目录相同；当前平台未提供同目录进程清单，空线索不证明进程已停止。
      </p>
      <ReleaseButton available={view.canOpen} onOpen={() => setOpened(true)} />
      <ReleaseStep available={view.canSubmit} item={item} onConfirmed={onConfirmed} onCancel={() => setOpened(false)} />
    </section>
  );
}

function ReleaseButton({ available, onOpen }: { available: boolean; onOpen: () => void }) {
  if (!available) return null;
  return (
    <button type="button" className="mt-2 text-brand underline" onClick={onOpen}>
      我已确认相关进程不在运行，解除占用…
    </button>
  );
}

type ConfirmationProps = { item: ProcessRecovery; onConfirmed: (item: ProcessRecovery) => void; onCancel: () => void };

function ReleaseStep({ available, ...props }: ConfirmationProps & { available: boolean }) {
  if (!available) return null;
  return <ReleaseConfirmation {...props} />;
}

function ReleaseConfirmation({ item, onConfirmed, onCancel }: ConfirmationProps) {
  const [stopped, setStopped] = useState(false);
  const [note, setNote] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const request = releaseRequest(item, stopped, note, busy);
  const confirm = (event: FormEvent) => {
    event.preventDefault();
    if (!request) return;
    setBusy(true);
    void invoke<ProcessRecovery>('confirm_process_release', { request })
      .then(onConfirmed, (e: unknown) => setError(String(e)))
      .finally(() => setBusy(false));
  };
  return (
    <form
      onSubmit={confirm}
      role="alertdialog"
      aria-label="确认解除此遗留进程的占用"
      className="mt-2 flex flex-col gap-2 rounded border border-line p-3"
    >
      <p className="text-body">
        此操作不会停止任何进程。你需要自行检查并确认本对象的相关进程已经停止；确认将保存为「用户确认、未经核对」，原命令的未知结局仍然保留。其他未决对象继续占用
        Workspace。
      </p>
      <label className="flex items-start gap-2 text-primary">
        <input type="checkbox" checked={stopped} disabled={busy} onChange={(e) => setStopped(e.target.checked)} />
        我已确认上述具体命令及其相关进程均已停止
      </label>
      <label className="flex flex-col gap-1 text-body">
        确认说明（必填）
        <textarea
          value={note}
          disabled={busy}
          maxLength={1000}
          onChange={(e) => setNote(e.target.value)}
          className="rounded border border-line bg-base p-2"
        />
      </label>
      <p className="text-err empty:hidden">{error}</p>
      <div className="flex gap-2">
        <button type="button" disabled={busy} onClick={onCancel} className="rounded border border-line px-2 py-1">
          取消
        </button>
        <button
          type="submit"
          disabled={!request}
          className="rounded border border-line px-2 py-1 text-brand disabled:opacity-50"
        >
          {savingLabel(busy)}
        </button>
      </div>
    </form>
  );
}
