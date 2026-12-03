import { listen } from '@tauri-apps/api/event';
import { useEffect, useState, type RefObject } from 'react';
import { monaco } from '../monaco.ts';
import type { EffectiveTheme } from '../theme/index.ts';
import { EVENT_EDIT_HISTORY, followEditHistoryMenu } from './editHistoryMenu.ts';
import {
  createMonacoLayoutGate,
  layoutMonacoInContainer,
  syncMonacoTheme,
  type CursorPosition,
} from './editorLifecycle.ts';

/** 订阅原生 Edit 菜单派发的 undo/redo 事件，按焦点路由到 Monaco 或原生可编辑控件。 */
export function useEditHistoryMenu(): void {
  useEffect(
    () =>
      followEditHistoryMenu((onPayload) => listen<unknown>(EVENT_EDIT_HISTORY, (event) => onPayload(event.payload)), {
        monaco: monaco.editor,
        get activeElement() {
          return document.activeElement;
        },
        execCommand: (action) => document.execCommand(action),
      }),
    [],
  );
}

/** 随有效主题原位热切换 Monaco 全局主题（同时覆盖普通与 Diff 编辑器，不重建实例或模型）。 */
export function useMonacoThemeSync(effective: EffectiveTheme): void {
  useEffect(() => {
    syncMonacoTheme(monaco.editor, effective);
  }, [effective]);
}

/**
 * 监听 Monaco 容器的可见性与尺寸变化：
 * 从 `hidden` / 零尺寸恢复到非零宽高时对容器内全部普通与 Diff Monaco 实例调用一次 `layout()`。
 */
export function useMonacoContainerLayout(containerRef: RefObject<HTMLElement | null>, visible: boolean): void {
  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const gate = createMonacoLayoutGate(() => {
      layoutMonacoInContainer(el, monaco.editor);
    });
    const measure = () => {
      const rect = el.getBoundingClientRect();
      gate.observe(visible, { width: rect.width, height: rect.height });
    };
    measure();
    const rafId = requestAnimationFrame(measure);
    const observer =
      typeof ResizeObserver === 'function'
        ? new ResizeObserver((entries) => {
            const box = entries[0]?.contentRect;
            if (box) {
              gate.observe(visible, { width: box.width, height: box.height });
            } else {
              measure();
            }
          })
        : undefined;
    observer?.observe(el);
    return () => {
      cancelAnimationFrame(rafId);
      observer?.disconnect();
      gate.reset();
    };
  }, [containerRef, visible]);
}

/** 从已挂载的 Monaco 实例订阅光标行列变化，供编辑器底部状态栏实时显示。 */
export function useMonacoCursor(
  containerRef: RefObject<HTMLElement | null>,
  activeKey: string | undefined,
  shown: boolean,
): CursorPosition | undefined {
  const [cursor, setCursor] = useState<CursorPosition | undefined>();

  useEffect(() => {
    const el = containerRef.current;
    if (!el || !shown || !activeKey) {
      setCursor(undefined);
      return;
    }
    const ed = monaco.editor.getEditors().find((item) => {
      const node = item.getContainerDomNode();
      return node === el || el.contains(node);
    });
    if (!ed) return;
    const syncPosition = () => {
      const pos = ed.getPosition();
      setCursor(pos ? { line: pos.lineNumber, column: pos.column } : undefined);
    };
    syncPosition();
    const cursorSub = ed.onDidChangeCursorPosition(syncPosition);
    const modelSub = ed.onDidChangeModel(syncPosition);
    return () => {
      cursorSub.dispose();
      modelSub.dispose();
    };
  }, [containerRef, activeKey, shown]);

  return cursor;
}
