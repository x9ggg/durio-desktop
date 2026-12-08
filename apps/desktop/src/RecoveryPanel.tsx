import { invoke } from '@tauri-apps/api/core';
import { useEffect, useId, useMemo, useState, type FormEvent } from 'react';
import type { ProcessRecovery } from '@durio/protocol';
import { shownCommand } from './contentCleanupView.ts';
import { releaseCard, releaseLines, releaseRequest, savingLabel } from './recoveryReleaseView.ts';
import { latestOnly } from './runView.ts';
import { Button, KeyValueGrid, Notice } from './ui/index.ts';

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
  const matched = items.filter((item) => item.runId === runId);
  if (matched.length === 0 && !error) return null;
  return (
    <div className="flex flex-col gap-2">
      {matched.map((item) => (
        <RecoveryCard
          key={item.id}
          item={item}
          onConfirmed={(updated) => setItems((current) => current.map((c) => (c.id === updated.id ? updated : c)))}
        />
      ))}
      {error && (
        <Notice tone="err" className="du-rpanel-notice">
          {error}
        </Notice>
      )}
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
      {error && (
        <Notice tone="err" className="du-rpanel-notice">
          {error}
        </Notice>
      )}
    </div>
  );
}

function RecoveryCard({ item, onConfirmed }: { item: ProcessRecovery; onConfirmed: (item: ProcessRecovery) => void }) {
  const [opened, setOpened] = useState(false);
  const view = releaseCard(item, opened);
  const lines = releaseLines(item);
  return (
    <Notice tone="warn" title={`遗留进程 · ${view.title}`} className="du-rpanel-notice">
      <div className="mt-1.5 flex flex-col gap-1.5 text-xs">
        <KeyValueGrid
          sans
          entries={[
            ['命令', shownCommand(item.command)],
            ['工作目录', item.workspaceRoot],
            ['对象', view.subject],
          ]}
        />
        {lines.map((line) => (
          <p key={line} className="break-all text-muted">
            {line}
          </p>
        ))}
        <p className="text-muted">
          线索来自原命令登记与原进程组历史记录，不证明成员的工作目录相同；当前平台未提供同目录进程清单，空线索不证明进程已停止。
        </p>
        <ReleaseButton available={view.canOpen} onOpen={() => setOpened(true)} />
        <ReleaseStep
          available={view.canSubmit}
          item={item}
          onConfirmed={onConfirmed}
          onCancel={() => setOpened(false)}
        />
      </div>
    </Notice>
  );
}

function ReleaseButton({ available, onOpen }: { available: boolean; onOpen: () => void }) {
  if (!available) return null;
  return (
    <div className="du-notice-actions">
      <Button size="sm" variant="ghost" onClick={onOpen}>
        我已确认相关进程不在运行，解除占用…
      </Button>
    </div>
  );
}

type ConfirmationProps = { item: ProcessRecovery; onConfirmed: (item: ProcessRecovery) => void; onCancel: () => void };

function ReleaseStep({ available, ...props }: ConfirmationProps & { available: boolean }) {
  if (!available) return null;
  return <ReleaseConfirmation {...props} />;
}

function ReleaseConfirmation({ item, onConfirmed, onCancel }: ConfirmationProps) {
  const noteId = useId();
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
      className="mt-1 flex flex-col gap-2 rounded-md border border-line bg-raised p-2.5 text-xs"
    >
      <p className="text-body">
        此操作不会停止任何进程。你需要自行检查并确认本对象的相关进程已经停止；确认将保存为「用户确认、未经核对」，原命令的未知结局仍然保留。其他未决对象继续占用
        Workspace。
      </p>
      <label className="flex items-start gap-2 text-primary">
        <input type="checkbox" checked={stopped} disabled={busy} onChange={(e) => setStopped(e.target.checked)} />
        我已确认上述具体命令及其相关进程均已停止
      </label>
      <div className="flex flex-col gap-1 text-body">
        <label htmlFor={noteId}>确认说明（必填）</label>
        <div className="du-field-box du-field-multi">
          <textarea
            id={noteId}
            value={note}
            disabled={busy}
            maxLength={1000}
            rows={3}
            onChange={(e) => setNote(e.target.value)}
          />
        </div>
      </div>
      {error && <p className="text-err">{error}</p>}
      <div className="du-notice-actions">
        <Button type="button" size="sm" variant="ghost" disabled={busy} onClick={onCancel}>
          取消
        </Button>
        <Button type="submit" size="sm" variant="danger" disabled={!request}>
          {savingLabel(busy)}
        </Button>
      </div>
    </form>
  );
}
