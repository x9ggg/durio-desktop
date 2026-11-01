// PROTOTYPE (ticket 29) — pure address policy for the egress broker. Throwaway.
import { isIP } from 'node:net';

function v4ToInt(ip) {
  const p = ip.split('.').map(Number);
  return ((p[0] << 24) >>> 0) + (p[1] << 16) + (p[2] << 8) + p[3];
}
function inV4(ip, cidr) {
  const [base, bits] = cidr.split('/');
  const mask = bits === '0' ? 0 : (0xffffffff << (32 - Number(bits))) >>> 0;
  return ((v4ToInt(ip) & mask) >>> 0) === ((v4ToInt(base) & mask) >>> 0);
}
const V4_KINDS = [
  ['0.0.0.0/8', 'unspecified'],
  ['127.0.0.0/8', 'loopback'],
  ['10.0.0.0/8', 'private'],
  ['172.16.0.0/12', 'private'],
  ['192.168.0.0/16', 'private'],
  ['100.64.0.0/10', 'cgnat'],
  ['169.254.0.0/16', 'link-local'],
  ['224.0.0.0/4', 'multicast'],
  ['255.255.255.255/32', 'broadcast'],
  ['240.0.0.0/4', 'reserved'],
  ['192.0.0.0/24', 'reserved'],
  ['192.0.2.0/24', 'reserved'],
  ['198.51.100.0/24', 'reserved'],
  ['203.0.113.0/24', 'reserved'],
  ['198.18.0.0/15', 'benchmark'],
];
function classifyV4(ip) {
  for (const [cidr, kind] of V4_KINDS) if (inV4(ip, cidr)) return kind;
  return 'public';
}

function expandV6(ip) {
  // returns 8 hextets as numbers; handles :: and embedded dotted v4
  let s = ip;
  let embedded = null;
  const m = s.match(/^(.*:)(\d+\.\d+\.\d+\.\d+)$/);
  if (m) {
    embedded = m[2];
    const n = v4ToInt(embedded);
    s = m[1] + ((n >>> 16) & 0xffff).toString(16) + ':' + (n & 0xffff).toString(16);
  }
  const halves = s.split('::');
  const head = halves[0] ? halves[0].split(':') : [];
  const tail = halves.length > 1 && halves[1] ? halves[1].split(':') : [];
  const fill = 8 - head.length - tail.length;
  const parts = [...head, ...Array(halves.length > 1 ? fill : 0).fill('0'), ...tail].map((h) => parseInt(h, 16));
  return { parts, embedded };
}
function classifyV6(ip) {
  const { parts } = expandV6(ip);
  const [h0, h1, h2, h3, h4, h5, h6, h7] = parts;
  const lowV4 = () => `${h6 >> 8}.${h6 & 0xff}.${h7 >> 8}.${h7 & 0xff}`;
  if (parts.every((p) => p === 0)) return { kind: 'unspecified' };
  if (parts.slice(0, 7).every((p) => p === 0) && h7 === 1) return { kind: 'loopback' };
  if (parts.slice(0, 5).every((p) => p === 0) && h5 === 0xffff) return { kind: classifyV4(lowV4()), via: 'v4-mapped', inner: lowV4() };
  if (parts.slice(0, 6).every((p) => p === 0)) return { kind: classifyV4(lowV4()), via: 'v4-compatible', inner: lowV4() };
  if (h0 === 0x64 && h1 === 0xff9b && h2 === 0 && h3 === 0 && h4 === 0 && h5 === 0) return { kind: classifyV4(lowV4()), via: 'nat64', inner: lowV4() };
  if (h0 === 0x2002) { const inner = `${h1 >> 8}.${h1 & 0xff}.${h2 >> 8}.${h2 & 0xff}`; return { kind: classifyV4(inner), via: '6to4', inner }; }
  if ((h0 & 0xffc0) === 0xfe80) return { kind: 'link-local' };
  if ((h0 & 0xfe00) === 0xfc00) return { kind: 'ula' };
  if ((h0 & 0xffc0) === 0xfec0) return { kind: 'site-local' };
  if ((h0 & 0xff00) === 0xff00) return { kind: 'multicast' };
  if (h0 === 0x2001 && h1 === 0x0db8) return { kind: 'reserved' };
  if (h0 === 0x0100 && h1 === 0 && h2 === 0 && h3 === 0) return { kind: 'reserved' };
  return { kind: 'public' };
}

export function classifyAddress(addr) {
  const fam = isIP(addr);
  if (fam === 4) return { family: 4, kind: classifyV4(addr) };
  if (fam === 6) return { family: 6, ...classifyV6(addr.replace(/%.*$/, '')) };
  return { family: 0, kind: 'invalid' };
}

// Policy: only 'public' may leave the host. 'benchmark' (198.18/15) is kept public-by-policy
// because the ticket's deny list does not name it; the report flags that this host resolves
// public names into 198.18/15 (fake-ip TUN), so it must stay allowed for anything to work.
export const PUBLIC_KINDS = new Set(['public', 'benchmark']);

export function decideAddress(addr, grant = {}) {
  const c = classifyAddress(addr);
  if (PUBLIC_KINDS.has(c.kind)) return { allow: true, ...c, reason: 'public' };
  return { allow: false, ...c, reason: `non-public:${c.kind}${c.via ? '/' + c.via : ''}` };
}

// decide a (host, port) using a resolver: resolve(host) -> Promise<string[]> of addresses.
// Deny if ANY resolved address is non-public (avoids mixed-record pinning); connect to the first.
export async function decideTarget(host, port, grant, resolve) {
  const bare = host.replace(/^\[|\]$/g, '');
  if (grant?.revoked) return { allow: false, reason: 'revoked', host, port };
  let addrs;
  if (isIP(bare)) addrs = [bare];
  else {
    try { addrs = await resolve(bare); } catch (e) { return { allow: false, reason: `dns-fail:${e.code || e.message}`, host, port }; }
    if (!addrs?.length) return { allow: false, reason: 'dns-empty', host, port };
  }
  const decisions = addrs.map((a) => ({ addr: a, ...decideAddress(a, grant) }));
  const bad = decisions.find((d) => !d.allow);
  if (bad) return { allow: false, reason: bad.reason, host, port, resolved: decisions, denied: bad.addr };
  return { allow: true, reason: 'public', host, port, resolved: decisions, connectTo: decisions[0].addr };
}
