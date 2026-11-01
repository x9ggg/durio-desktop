// Pure helpers: turn raw observations into recorded facts. No DOM, no Tauri, so they run under node --test.
const ERRNO_CODES = { 1: 'EPERM', 2: 'ENOENT', 13: 'EACCES' };
const KINDS = ['access', 'create', 'modify', 'remove', 'any', 'other'];

function parseOsError(message) {
  const match = /\(os error (\d+)\)/.exec(message);
  return match ? Number(match[1]) : null;
}

/** @param {unknown} err a message string, an Error, or the host's { raw_os_error, message } */
export function classifyFsError(err) {
  const message = typeof err === 'string' ? err : err && typeof err === 'object' && typeof err.message === 'string' ? err.message : '';
  const structured = err && typeof err === 'object' && Number.isInteger(err.raw_os_error) ? err.raw_os_error : null;
  const errno = structured ?? parseOsError(message);
  if (errno !== null) return { code: ERRNO_CODES[errno] ?? 'UNKNOWN', errno };
  if (message.startsWith('forbidden path:')) return { code: 'SCOPE', errno: null };
  return { code: 'UNKNOWN', errno: null };
}

/** notify's EventKind as the fs plugin serialises it: 'any' | 'other' | { access|create|modify|remove: {...} } */
export function kindOf(type) {
  if (typeof type === 'string') return KINDS.includes(type) ? type : 'other';
  if (type && typeof type === 'object') {
    const key = Object.keys(type)[0];
    return KINDS.includes(key) ? key : 'other';
  }
  return 'other';
}

/** @param {Array<{type: unknown, paths?: string[], attrs?: unknown}>} events */
export function summarizeWatch(events) {
  const byKind = Object.fromEntries(KINDS.map((k) => [k, 0]));
  const paths = new Set();
  let rescan = false;
  for (const event of events) {
    byKind[kindOf(event.type)] += 1;
    for (const p of event.paths ?? []) paths.add(p);
    if (event.attrs && typeof event.attrs === 'object' && event.attrs.flag === 'rescan') rescan = true;
  }
  let burstFiles = 0;
  let sidecars = 0;
  for (const p of paths) {
    if (/\/burst\/\d+\.txt$/.test(p)) burstFiles += 1;
    if (/\/\._[^/]*$/.test(p)) sidecars += 1;
  }
  return { total: events.length, byKind, rescan, distinctPaths: paths.size, burstFiles, sidecars };
}
