import { Terminal } from '@xterm/xterm';
import { WebglAddon } from '@xterm/addon-webgl';
import { CanvasAddon } from '@xterm/addon-canvas';
import '@xterm/xterm/css/xterm.css';
import { report, sleep } from './report';

export function webglContexts() {
  const gl2 = document.createElement('canvas').getContext('webgl2');
  const gl1 = document.createElement('canvas').getContext('webgl');
  const gl = (gl2 ?? gl1) as WebGLRenderingContext | null;
  const dbg = gl?.getExtension('WEBGL_debug_renderer_info');
  return {
    webgl2: !!gl2,
    webgl1: !!gl1,
    renderer: gl ? String(dbg ? gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL) : gl.getParameter(gl.RENDERER)) : null,
    devicePixelRatio,
  };
}

const write = (term: Terminal, data: string) => new Promise<void>((r) => term.write(data, r));
const line0 = (term: Terminal) => term.buffer.active.getLine(0)?.translateToString(true) ?? null;
const open = (el: HTMLElement) => {
  const term = new Terminal({ rows: 6, cols: 60, fontSize: 13 });
  term.open(el);
  return term;
};

export async function domTerminal(el: HTMLElement) {
  const term = open(el);
  await write(term, 'hello-dom 中文 ✓');
  await sleep(100);
  return { term, detail: { line0: line0(term), canvasCount: el.querySelectorAll('canvas').length, rowDivs: el.querySelectorAll('.xterm-rows > div').length, hasTextarea: !!term.textarea } };
}

export async function webglTerminal(el: HTMLElement) {
  const term = open(el);
  const addon = new WebglAddon();
  let contextLost = false;
  addon.onContextLoss(() => { contextLost = true; });
  term.loadAddon(addon);
  await write(term, 'hello-webgl 中文 ✓');
  await sleep(300);
  return { term, detail: { line0: line0(term), canvasCount: el.querySelectorAll('canvas').length, contextLost, textureAtlas: !!addon.textureAtlas } };
}

export async function canvasTerminal(el: HTMLElement) {
  const term = open(el);
  const addon = new CanvasAddon();
  term.loadAddon(addon);
  await write(term, 'hello-canvas 中文 ✓');
  await sleep(300);
  return { term, detail: { line0: line0(term), canvasCount: el.querySelectorAll('canvas').length, textureAtlas: !!addon.textureAtlas } };
}

/** HITL evidence: IME composition, paste and what the terminal would hand to a PTY. */
export function observeInput(term: Terminal, label: string) {
  const ta = term.textarea;
  if (!ta) return;
  ta.addEventListener('compositionstart', () => void report({ item: 2, probe: `xterm.${label}.ime.compositionstart`, status: 'info' }));
  ta.addEventListener('compositionend', (e) => void report({ item: 2, probe: `xterm.${label}.ime.compositionend`, status: 'info', detail: { data: e.data } }));
  ta.addEventListener('paste', (e) => {
    const text = e.clipboardData?.getData('text') ?? '';
    void report({ item: 2, probe: `xterm.${label}.paste`, status: 'info', detail: { length: text.length, head: text.slice(0, 40) } });
  });
  term.onData((d) => {
    // Local echo (no shell behind these terminals): what a PTY would receive is written straight back.
    term.write(d === '\r' ? '\r\n' : d === '\x7f' ? '\b \b' : d);
    void report({ item: 2, probe: `xterm.${label}.onData`, status: 'info', detail: { data: d, codePoints: [...d].map((c) => c.codePointAt(0)) } });
  });
  term.onSelectionChange(() => {
    const s = term.getSelection();
    if (s) void report({ item: 2, probe: `xterm.${label}.selection`, status: 'info', detail: { length: s.length, head: s.slice(0, 40) } });
  });
}

export function observeClipboard() {
  document.addEventListener('copy', () => void report({ item: 2, probe: 'document.copy', status: 'info', detail: { selection: String(getSelection() ?? '').slice(0, 40) } }));
  return {
    navigatorClipboard: !!navigator.clipboard,
    readText: typeof navigator.clipboard?.readText,
    writeText: typeof navigator.clipboard?.writeText,
    execCommandCopySupported: typeof document.queryCommandSupported === 'function' ? document.queryCommandSupported('copy') : null,
  };
}
