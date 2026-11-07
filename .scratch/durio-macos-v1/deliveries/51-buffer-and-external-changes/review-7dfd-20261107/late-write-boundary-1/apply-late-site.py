"""Select one installed Mutator AST site anchored in the live-revision comparison."""
from dataclasses import asdict
import hashlib
import json
from pathlib import Path
import sys

from mutator.functions import sites_in_file
from mutator.sites import apply_site

path, output = map(Path, sys.argv[1:])
before = path.read_bytes()
source = before.decode()
anchors = [index for index, line in enumerate(source.splitlines(), 1)
           if "permit.0.get(target) == Some(version)" in line]
assert len(anchors) == 1, anchors
sites = [site for site in sites_in_file(source, path.resolve(), Path.cwd(), path.as_posix())
         if site.name == "recheck_overwrite" and site.line == anchors[0]
         and site.original == "==" and site.mutant == "!="]
assert len(sites) == 1, sites
site = sites[0]
mutant = apply_site(source, site.start, site.end, site.mutant).encode()
output.write_text(json.dumps(asdict(site) | {"before": hashlib.sha256(before).hexdigest(),
                                           "after": hashlib.sha256(mutant).hexdigest()},
                             ensure_ascii=False, indent=2) + "\n")
path.write_bytes(mutant)
