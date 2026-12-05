import type { QuitDiscard, QuitResource, QuitResourceState, QuitView } from '@durio/protocol';

export type QuitClientState = { view: QuitView; busy: boolean; problem?: string };
export type QuitHost = {
  read: () => Promise<QuitView>;
  confirm: (id: string) => Promise<QuitView>;
  finish: (id: string, discards: QuitDiscard[]) => Promise<QuitView>;
  force: (id: string, discards: QuitDiscard[]) => Promise<QuitView>;
  cancel: (id: string) => Promise<QuitView>;
};
export type QuitBuffers = {
  begin: (id: string) => void;
  cancel: () => void;
  choose: (id: string, key: string, choice: 'save' | 'discard') => Promise<boolean>;
  protect: (id: string) => Promise<boolean>;
  discards: (id: string) => QuitDiscard[] | undefined;
  resume: () => void;
};

const IDLE: QuitView = { revision: 0, id: null, phase: 'idle', resources: [], problems: [] };
export const idleQuitState = (): QuitClientState => ({ view: IDLE, busy: false });
export const QUIT_RESOURCE_STATE_LABEL: Record<QuitResourceState, string> = {
  active: '运行中',
  paused: '已暂停',
  queued: '排队中',
  stopping: '正在停止',
  ended: '已结束',
  unresolved: '未决',
};

/** 退出面板单源状态文案，显式区分运行中、已暂停与排队中的 Run（票 172、票 173）。 */
export function quitResourceStateLabel(state: QuitResourceState): string {
  return QUIT_RESOURCE_STATE_LABEL[state];
}

/** 汇总退出捕获对象中的运行中、已暂停与排队中 Run 数量（票 172、票 173）。 */
export function summarizeQuitResources(resources: readonly QuitResource[]): {
  runningRuns: number;
  pausedRuns: number;
  queuedRuns: number;
} {
  let runningRuns = 0;
  let pausedRuns = 0;
  let queuedRuns = 0;
  for (const resource of resources) {
    if (resource.kind === 'queuedRun') {
      if (resource.state !== 'ended') queuedRuns += 1;
      continue;
    }
    if (resource.kind !== 'run') continue;
    if (resource.state === 'paused') pausedRuns += 1;
    else if (resource.state === 'active' || resource.state === 'stopping') runningRuns += 1;
  }
  return { runningRuns, pausedRuns, queuedRuns };
}

/** 将退出面板资源区分为活动/暂停执行项与单独展示的排队项（票 173）。 */
export function partitionQuitResources(resources: readonly QuitResource[]): {
  activeResources: QuitResource[];
  queuedResources: QuitResource[];
} {
  const activeResources: QuitResource[] = [];
  const queuedResources: QuitResource[] = [];
  for (const resource of resources) {
    if (resource.kind === 'queuedRun') queuedResources.push(resource);
    else activeResources.push(resource);
  }
  return { activeResources, queuedResources };
}

export function canCancelQuit(view: QuitView) {
  return !['committing', 'exiting'].includes(view.phase);
}
type Current = () => boolean;

/** Tauri 命令与编辑器的退出屏障；请求本身只展示，不隐式确认或控制执行。 */
export function followQuit(host: QuitHost, buffers: QuitBuffers, render: (state: QuitClientState) => void) {
  return new QuitController(host, buffers, render);
}

class QuitController {
  private readonly state = idleQuitState();
  private action = 0;
  private readonly host: QuitHost;
  private readonly buffers: QuitBuffers;
  private readonly render: (state: QuitClientState) => void;

  constructor(host: QuitHost, buffers: QuitBuffers, render: (state: QuitClientState) => void) {
    this.host = host;
    this.buffers = buffers;
    this.render = render;
  }

  private publish() {
    this.render({ ...this.state });
  }

  show(view: QuitView) {
    if (view.revision <= this.state.view.revision) return;
    if (view.id !== this.state.view.id) {
      ++this.action;
      this.state.busy = false;
      this.state.problem = undefined;
    }
    this.state.view = view;
    if (view.id) this.buffers.begin(view.id);
    else this.buffers.cancel();
    if (view.phase === 'pending' || view.phase === 'idle') this.buffers.resume();
    this.publish();
  }

  async refresh() {
    this.show(await this.host.read());
  }

  private async act(work: (id: string, current: Current) => Promise<void>, replace = false) {
    const id = this.state.view.id;
    if (!id || (this.state.busy && !replace)) return;
    const token = ++this.action;
    const current = () => token === this.action && this.state.view.id === id;
    this.state.busy = true;
    this.state.problem = undefined;
    this.publish();
    try {
      await work(id, current);
    } catch (e) {
      if (current()) {
        this.state.problem = String(e);
        if (canCancelQuit(this.state.view)) this.buffers.resume();
      }
    } finally {
      if (current()) {
        this.state.busy = false;
        this.publish();
      }
    }
  }

  private async protect(id: string, current: Current) {
    const ready = await this.buffers.protect(id);
    if (!current()) return undefined;
    const discards = ready ? this.buffers.discards(id) : undefined;
    if (!discards) {
      this.buffers.resume();
      this.state.problem = '缓冲内容已变化，或保存／草稿记录尚未完成。请处理后再确认退出。';
    }
    return discards;
  }

  choose(key: string, choice: 'save' | 'discard') {
    return this.act(async (id, current) => {
      const handled = await this.buffers.choose(id, key, choice);
      if (current() && !handled) this.state.problem = '内容已变化或记录未完成，请重新处理这份缓冲。';
    });
  }

  confirm() {
    if (!['review', 'ready'].includes(this.state.view.phase)) return Promise.resolve();
    return this.act((id, current) => this.confirmProtected(id, current));
  }

  private async confirmProtected(id: string, current: Current) {
    if (!(await this.protect(id, current))) return;
    if (this.state.view.phase !== 'ready') {
      const view = await this.host.confirm(id);
      if (!current()) return;
      this.show(view);
    }
    await this.finishReady(id, current);
  }

  private async finishReady(id: string, current: Current) {
    if (this.state.view.phase === 'ready') await this.finalCommand(id, current, this.host.finish);
  }

  force() {
    if (this.state.view.phase !== 'pending') return Promise.resolve();
    return this.act((id, current) => this.finalCommand(id, current, this.host.force));
  }

  private async finalCommand(id: string, current: Current, submit: QuitHost['finish']) {
    const discards = await this.protect(id, current);
    if (!discards || !current()) return;
    const view = await submit(id, discards);
    if (current()) this.show(view);
  }

  cancel() {
    if (!canCancelQuit(this.state.view)) return Promise.resolve();
    return this.act(async (id, current) => {
      const view = await this.host.cancel(id);
      if (current()) this.show(view);
    }, true);
  }
}
