// PROTOTYPE (ticket 33) — DNS-over-HTTPS resolver for the egress broker. Throwaway.
// Why: this host runs a fake-ip TUN; the system resolver (and any UDP/53 query) returns 198.18/15 for every name,
// so an address-based policy judged on system DNS would be blind. DoH returns the real records.
export async function resolveDoH(host, { endpoint = 'https://cloudflare-dns.com/dns-query', timeoutMs = 8000 } = {}) {
  const out = [];
  for (const type of ['A', 'AAAA']) {
    const res = await fetch(`${endpoint}?name=${encodeURIComponent(host)}&type=${type}`, { headers: { accept: 'application/dns-json' }, signal: AbortSignal.timeout(timeoutMs) });
    if (!res.ok) throw Object.assign(new Error(`doh-http-${res.status}`), { code: `DOH${res.status}` });
    const json = await res.json();
    for (const a of json.Answer ?? []) if (a.type === 1 || a.type === 28) out.push(a.data);
  }
  if (!out.length) throw Object.assign(new Error('dns-empty'), { code: 'ENOTFOUND' });
  return out;
}
