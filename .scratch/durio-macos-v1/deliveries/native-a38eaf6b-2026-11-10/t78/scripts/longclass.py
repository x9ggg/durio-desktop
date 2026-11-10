import json, re, sys, collections
c = collections.Counter()
def walk(o, path):
    if isinstance(o, dict):
        for k, v in o.items(): walk(v, path + "." + k)
    elif isinstance(o, list):
        for v in o: walk(v, path + "[]")
    elif isinstance(o, str):
        for m in re.finditer(r"[A-Za-z0-9+/=_-]{40,}", o):
            s = m.group(0)
            kind = ("path" if "/" in s else "hex/uuid-ish" if re.fullmatch(r"[0-9a-f-]+", s) else "self-check-id" if s.startswith("self-check-") else "other")
            c[(re.sub(r"\[\]", "", path), kind)] += 1
for i, l in enumerate(open(sys.argv[1], encoding="utf-8")):
    walk(json.loads(l), "")
for (p, k), n in sorted(c.items()): print(n, k, p)
