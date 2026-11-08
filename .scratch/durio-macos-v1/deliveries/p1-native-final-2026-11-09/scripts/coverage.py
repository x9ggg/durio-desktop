#!/usr/bin/env python3
"""合并两轮（含二次实例）实际 profraw，导出 N 宿主 LCOV，并只把与产品字节相同的行映射回产品 main.rs。

用法：coverage.py PARAMS.json（全部 round 结束、App 均已退出后运行）
guard、NoCredentials、空模型来源及被改写的行没有产品行号，不计入产品覆盖。
"""
import difflib
import json
import re
import subprocess
import sys
from pathlib import Path

import nf_common as c

CALLBACKS = ("setup", "setup_window", "claim_instance", "export_diagnostics")
MAIN = "apps/desktop/src-tauri/src/main.rs"


def spans(lines):
    """顶层函数从 `fn NAME(` 行到其后第一处列 0 的 `}`。"""
    found = {}
    for name in CALLBACKS:
        pattern = re.compile(rf"^(async )?fn {name}\(")
        start = next(i for i, line in enumerate(lines) if pattern.match(line))
        end = next(i for i in range(start, len(lines)) if lines[i] == "}")
        found[name] = (start + 1, end + 1)
    return found


def main(params_path):
    params = c.load_params(params_path)
    lay = c.layout(params)
    built = json.loads((lay["base"] / "built-binding.json").read_text())
    if c.sha(lay["binaryN"]) != built["n"]["appSha256"]:
        raise ValueError("N binary changed")
    raws = sorted(p for prof in lay["profiles"].values() for p in prof["profraw"].glob("*.profraw"))
    if not raws:
        raise ValueError("no native profiles were written")
    out = Path(params["evidenceRoot"]) / "coverage"
    out.mkdir(parents=True)
    sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
    host = next(r.split(": ")[1] for r in subprocess.check_output(["rustc", "-vV"], text=True).splitlines() if r.startswith("host: "))
    tools = Path(sysroot) / "lib/rustlib" / host / "bin"
    merged = out / "native.profdata"
    subprocess.run([tools / "llvm-profdata", "merge", "-sparse", *raws, "-o", merged], check=True)
    lcov = out / "native.lcov"
    with lcov.open("xb") as f:
        subprocess.run([tools / "llvm-cov", "export", "--format=lcov", f"--instr-profile={merged}", lay["binaryN"]],
                       stdout=f, check=True)
    shell = (lay["srcN"] / MAIN).read_text().splitlines()
    product = (lay["src"] / MAIN).read_text().splitlines()
    to_product = {b + i + 1: a + i + 1
                  for a, b, n in difflib.SequenceMatcher(None, product, shell, autojunk=False).get_matching_blocks()
                  for i in range(n)}
    record = next(block for block in lcov.read_text().split("end_of_record\n")
                  if re.search(rf"^SF:.*{re.escape(str(lay['srcN'] / MAIN))}$", block, re.M))
    hits = {}
    for line, count in re.findall(r"^DA:(\d+),(\d+)", record, re.M):
        if int(line) in to_product:
            hits[to_product[int(line)]] = int(count)
    report = {}
    for name, (start, end) in spans(product).items():
        lines = {n: h for n, h in hits.items() if start <= n <= end}
        report[name] = {"productLines": [start, end], "instrumented": len(lines),
                        "covered": sum(h > 0 for h in lines.values()), "hits": lines}
    mapped = out / "main.product.lcov"
    with mapped.open("x") as f:
        f.write(f"SF:{Path(params['intRepo']) / MAIN}\n")
        for line, count in sorted(hits.items()):
            f.write(f"DA:{line},{count}\n")
        f.write(f"LF:{len(hits)}\nLH:{sum(h > 0 for h in hits.values())}\nend_of_record\n")
    c.bind(out / "callbacks.json", {
        "binarySha256": built["n"]["appSha256"], "profraw": {str(p): c.sha(p) for p in raws},
        "profdataSha256": c.sha(merged), "lcovSha256": c.sha(lcov), "productMainSha256": c.sha(lay["src"] / MAIN),
        "callbacks": report,
        "note": "only byte-identical product lines carry native counters; shell-only lines are excluded",
    })
    print(json.dumps({k: (v["covered"], v["instrumented"]) for k, v in report.items()}))


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    main(sys.argv[1])
