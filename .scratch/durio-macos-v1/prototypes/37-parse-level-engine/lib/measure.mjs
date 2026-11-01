// PROTOTYPE (ticket 37) — timing/memory helpers; events are JSON lines on stdout read by run.mjs.
import { performance } from "node:perf_hooks";

export const now = () => performance.now();

export function mem({ gc = false } = {}) {
  if (gc) globalThis.gc?.();
  const m = process.memoryUsage();
  const r = process.resourceUsage();
  return { rss: m.rss, heapUsed: m.heapUsed, heapTotal: m.heapTotal, external: m.external, maxRSS: r.maxRSS * 1024 };
}

export function emit(type, data = {}) {
  process.stdout.write(JSON.stringify({ type, t: Date.now(), ...data }) + "\n");
}

export async function phase(name, fn, extra = {}) {
  emit("phase-start", { phase: name, ...extra });
  const t0 = now();
  const result = await fn();
  const ms = now() - t0;
  emit("phase-end", { phase: name, ms, mem: mem({ gc: true }), ...extra });
  return { result, ms };
}
