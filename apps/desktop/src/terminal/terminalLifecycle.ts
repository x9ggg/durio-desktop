import type { TermSize } from '@durio/protocol';
import { isPositiveRect, type ContainerRect } from '../editor/editorLifecycle.ts';
import { applyXtermTheme, type EffectiveTheme, type XtermThemeTarget } from '../theme/index.ts';

export type TerminalMountPhase = 'pending' | 'opened' | 'disposed';
export type TerminalObserveResult = 'waiting' | 'opened' | 'hidden' | 'visible' | 'disposed';

export type TerminalMountGate = {
  observe: (visible: boolean, rect: ContainerRect) => TerminalObserveResult;
  phase: () => TerminalMountPhase;
  isVisible: () => boolean;
  dispose: () => void;
};

export type TerminalMountGateHooks = {
  onOpen: () => void;
  onReappear?: () => void;
  onDispose?: () => void;
};

export type DeferredTerminalInstance<C = unknown> = XtermThemeTarget & {
  open: (container: C) => void;
  refresh?: (start: number, end: number) => void;
  clear?: () => void;
  rows: number;
  dispose: () => void;
};

export type ManagedScreenView = {
  resize: (size: TermSize) => void;
  dispose: () => void;
};

export type DeferredTerminalScreen<V extends ManagedScreenView> = {
  observe: (visible: boolean, rect: ContainerRect) => TerminalObserveResult;
  setTheme: (effective: EffectiveTheme) => void;
  setSize: (size: TermSize) => void;
  refresh: () => void;
  clear: () => void;
  view: () => V | undefined;
  phase: () => TerminalMountPhase;
  dispose: () => void;
};

export type DeferredTerminalScreenOptions<
  V extends ManagedScreenView,
  C = unknown,
  T extends DeferredTerminalInstance<C> = DeferredTerminalInstance<C>,
> = {
  container: C;
  initialSize: TermSize;
  initialTheme: EffectiveTheme;
  createTerminal: (size: TermSize) => T;
  startFollow: (term: T) => V;
  onViewChange?: (view: V | undefined) => void;
};

type MountGateState = {
  phase: TerminalMountPhase;
  currentlyVisible: boolean;
};

function observePending(state: MountGateState, ready: boolean, hooks: TerminalMountGateHooks): TerminalObserveResult {
  if (!ready) return 'waiting';
  state.phase = 'opened';
  hooks.onOpen();
  return 'opened';
}

function observeOpened(state: MountGateState, ready: boolean, hooks: TerminalMountGateHooks): TerminalObserveResult {
  if (!ready) {
    state.currentlyVisible = false;
    return 'hidden';
  }
  if (!state.currentlyVisible) {
    state.currentlyVisible = true;
    hooks.onReappear?.();
  }
  return 'visible';
}

/**
 * xterm 首次可见非零面积延迟 `open()` 与隐藏保活状态机：
 * - 抽屉折叠或容器任一维 <= 0 时停留在 `pending`，绝不调用 `term.open()`；
 * - 首次可见且宽高 > 0 时仅调用一次 `onOpen`，此后进入 `opened`；
 * - 后续折叠／切页仅标记隐藏，不销毁也不重订事件；再次可见仅通知 `onReappear`。
 */
export function createTerminalMountGate(hooks: TerminalMountGateHooks): TerminalMountGate {
  const state: MountGateState = { phase: 'pending', currentlyVisible: true };

  return {
    observe(visible: boolean, rect: ContainerRect): TerminalObserveResult {
      if (state.phase === 'disposed') return 'disposed';
      const ready = visible && isPositiveRect(rect);
      return state.phase === 'pending' ? observePending(state, ready, hooks) : observeOpened(state, ready, hooks);
    },
    phase(): TerminalMountPhase {
      return state.phase;
    },
    isVisible(): boolean {
      return state.phase === 'opened' && state.currentlyVisible;
    },
    dispose(): void {
      if (state.phase === 'disposed') return;
      const wasOpened = state.phase === 'opened';
      state.phase = 'disposed';
      if (wasOpened) hooks.onDispose?.();
    },
  };
}

type ScreenSlot<V extends ManagedScreenView, C, T extends DeferredTerminalInstance<C>> = {
  size: TermSize;
  theme: EffectiveTheme;
  term?: T;
  view?: V;
};

function openScreenSlot<V extends ManagedScreenView, C, T extends DeferredTerminalInstance<C>>(
  slot: ScreenSlot<V, C, T>,
  options: DeferredTerminalScreenOptions<V, C, T>,
): void {
  const nextTerm = options.createTerminal({ ...slot.size });
  applyXtermTheme(nextTerm, slot.theme);
  nextTerm.open(options.container);
  slot.term = nextTerm;
  slot.view = options.startFollow(nextTerm);
  options.onViewChange?.(slot.view);
}

function refreshScreenSlot<V extends ManagedScreenView, C, T extends DeferredTerminalInstance<C>>(
  slot: ScreenSlot<V, C, T>,
): void {
  if (slot.term && slot.term.rows > 0) {
    slot.term.refresh?.(0, slot.term.rows - 1);
  }
}

function disposeScreenSlot<V extends ManagedScreenView, C, T extends DeferredTerminalInstance<C>>(
  slot: ScreenSlot<V, C, T>,
  options: DeferredTerminalScreenOptions<V, C, T>,
): void {
  slot.view?.dispose();
  slot.view = undefined;
  slot.term?.dispose();
  slot.term = undefined;
  options.onViewChange?.(undefined);
}

/**
 * 单个终端实例的完整生命周期控制器：
 * 把延迟 `term.open()`、`followScreen` 单次订阅、Custard/Husk 原位主题热更新与固定网格尺寸变更收拢在一处。
 */
export function createDeferredTerminalScreen<
  V extends ManagedScreenView,
  C = unknown,
  T extends DeferredTerminalInstance<C> = DeferredTerminalInstance<C>,
>(options: DeferredTerminalScreenOptions<V, C, T>): DeferredTerminalScreen<V> {
  const slot: ScreenSlot<V, C, T> = {
    size: { ...options.initialSize },
    theme: options.initialTheme,
  };

  const gate = createTerminalMountGate({
    onOpen: () => openScreenSlot(slot, options),
    onReappear: () => refreshScreenSlot(slot),
    onDispose: () => disposeScreenSlot(slot, options),
  });

  return {
    observe: (visible, rect) => gate.observe(visible, rect),
    setTheme(effective: EffectiveTheme): void {
      slot.theme = effective;
      if (slot.term) applyXtermTheme(slot.term, effective);
    },
    setSize(size: TermSize): void {
      slot.size = { ...size };
      slot.view?.resize({ ...size });
    },
    refresh(): void {
      if (gate.isVisible()) refreshScreenSlot(slot);
    },
    clear: () => slot.term?.clear?.(),
    view: () => slot.view,
    phase: () => gate.phase(),
    dispose: () => gate.dispose(),
  };
}
