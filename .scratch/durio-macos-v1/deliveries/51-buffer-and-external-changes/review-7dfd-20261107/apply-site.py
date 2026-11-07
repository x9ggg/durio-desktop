"""Apply exactly one installed mutator AST site; a separate harness restores original bytes."""
from dataclasses import asdict
from pathlib import Path
import hashlib
import json
import sys

from mutator.functions import sites_in_file
from mutator.sites import apply_site

file, form, operator, replacing, destination = sys.argv[1:]
path = Path(file)
root = Path.cwd()
raw = path.read_bytes()
source = raw.decode("utf-8")
sites = [
    site for site in sites_in_file(source, root / path, root, file)
    if site.name == form and site.original == operator and site.mutant == replacing
]
assert len(sites) == 1, sites
site = sites[0]
mutant = apply_site(source, site.start, site.end, site.mutant).encode("utf-8")
report = {**asdict(site), "before": hashlib.sha256(raw).hexdigest(), "after": hashlib.sha256(mutant).hexdigest()}
Path(destination).write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n")
path.write_bytes(mutant)
