#!/usr/bin/env python3
"""Run Valgrind cachegrind (--branch-sim=yes) across L2/2MiB/16MiB caches for all prototype arms.

Reports exact Ir, D1mr, D1mw, DLmr (reads!), DLmw (writes!), Bcm (branch mispredicts) — separating
reads from writes per PR #4114.
"""
from __future__ import annotations

import json
import re
import subprocess
import sys
from pathlib import Path

EVENTS = ["Ir", "D1mr", "D1mw", "DLmr", "DLmw", "Bc", "Bcm", "Bi", "Bim"]


def parse_cg_summary(cg_out: Path) -> dict[str, int]:
    text = cg_out.read_text()
    events_line = None
    summary_line = None
    for line in text.splitlines():
        if line.startswith("events:"):
            events_line = line.split()[1:]
        elif line.startswith("summary:"):
            summary_line = [int(x) for x in line.split()[1:]]
    if not events_line or not summary_line:
        raise RuntimeError(f"missing events/summary in {cg_out}")
    return dict(zip(events_line, summary_line))


def parse_cg_fn_top(cg_out: Path, top_k: int = 12) -> list[dict]:
    res = subprocess.run(["cg_annotate", "--show-percs=no", str(cg_out)], capture_output=True, text=True, check=True)
    rows = []
    in_table = False
    for line in res.stdout.splitlines():
        if "PROGRAM TOTALS" in line:
            in_table = True
            continue
        if in_table and line.strip().startswith("---"):
            continue
        if in_table and ("file:function" in line):
            continue
        if in_table and line.strip():
            # Parse numbers then function name
            parts = line.strip().split()
            if len(parts) < 6 or not re.match(r"^[\d,]+$", parts[0]):
                continue
            nums = [int(x.replace(",", "")) for x in parts[:9]]
            fn = " ".join(parts[9:])
            if len(nums) == 9:
                rows.append({"fn": fn, "Ir": nums[0], "D1mr": nums[1], "D1mw": nums[2], "DLmr": nums[3], "DLmw": nums[4], "Bcm": nums[6]})
            if len(rows) >= top_k:
                break
    return rows


def main() -> None:
    if len(sys.argv) < 4:
        print("usage: run_cg_matrix.py OUT_JSON CORPUS LABEL1=BIN1 [LABEL2=BIN2 ...]", file=sys.stderr)
        sys.exit(2)
    out_json = Path(sys.argv[1])
    corpus = Path(sys.argv[2])
    arms = [tuple(a.split("=", 1)) for a in sys.argv[3:]]
    # Note: single worker (threads=1) matches deterministic per-worker cache simulation (output-hosted-links-cliff / #4111)
    geoms = [
        ("256K", "--I1=32768,8,64", "--D1=32768,8,64", "--LL=262144,8,64"),
        ("2M", "--I1=32768,8,64", "--D1=32768,8,64", "--LL=2097152,16,64"),
        ("16M", "--I1=32768,8,64", "--D1=32768,8,64", "--LL=16777216,16,64"),
    ]
    results: dict = {"corpus": str(corpus), "arms": {}}
    out_dir = out_json.parent / "cg_raw"
    out_dir.mkdir(parents=True, exist_ok=True)
    for label, bin_path in arms:
        results["arms"][label] = {}
        for gname, i1, d1, ll in geoms:
            cg_file = out_dir / f"{corpus.stem}_{label}_{gname}.cg"
            cmd = [
                "valgrind", "--tool=cachegrind", "--cache-sim=yes", "--branch-sim=yes",
                i1, d1, ll, f"--cachegrind-out-file={cg_file}",
                bin_path, "cg", str(corpus), "1",
            ]
            print(f"RUN {corpus.stem} {label} {gname} ...", flush=True)
            subprocess.run(cmd, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
            summ = parse_cg_summary(cg_file)
            results["arms"][label][gname] = summ
            print(f"  Ir={summ['Ir']:,}  D1mr={summ['D1mr']:,} D1mw={summ['D1mw']:,}  DLmr={summ['DLmr']:,} DLmw={summ['DLmw']:,}  Bcm={summ.get('Bcm', 0):,}", flush=True)
    out_json.write_text(json.dumps(results, indent=2))
    print(f"Wrote {out_json}")


if __name__ == "__main__":
    main()
