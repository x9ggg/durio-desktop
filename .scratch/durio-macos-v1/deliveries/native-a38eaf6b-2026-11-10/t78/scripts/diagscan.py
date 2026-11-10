import json, re, sys, collections
p = sys.argv[1]; raw = open(p, encoding="utf-8").read()
lines = [json.loads(l) for l in raw.splitlines() if l.strip()]
print("lines", len(lines))
types = collections.Counter(l.get("type") for l in lines); print("types", dict(types))
src = collections.Counter(l.get("source") for l in lines if l.get("type") == "log"); print("log sources", dict(src))
m = next((l for l in lines if l.get("type") == "metadata"), {})
print("metadata keys", sorted(m.keys()))
print("identifier", m.get("application", {}).get("identifier"), "logsAvailable", m.get("logsAvailable"), "gatewayProtocolVersion", m.get("gatewayProtocolVersion"), "system", m.get("system"))
st = m.get("startup"); print("startup type", type(st).__name__, "state", st.get("state") if isinstance(st, dict) else st)
s = next((l for l in lines if l.get("type") == "summary"), {}); print("summary", s)
for name, pat in [("sk-", r"sk-[A-Za-z0-9]"), ("authorization", r"(?i)authorization"), ("bearer", r"(?i)bearer"), ("x-api-key", r"(?i)x-api-key"), ("api_key", r"(?i)api[_-]?key"), ("secret", r"(?i)secret"), ("password", r"(?i)password"), ("token", r"(?i)token")]:
    print("scan", name, len(re.findall(pat, raw)))
print("scan long40", len(re.findall(r"[A-Za-z0-9+/=_-]{40,}", raw)))
