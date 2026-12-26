"""Run Valgrind Cachegrind at exact i9 geometry (L2=256KiB/4w, L3=2MiB/16w) on spi-math-basis-probe.

Extracts per-function Ir, Dr, Dw, D1mr, D1mw, LLmr, LLmw, Bc, Bcm for:
  - compact_4b_merge (4 B/run LF-edge builder, sequential F-bucket merge)
  - f_order_count_pass (pure Pass 1+2 counting + scatter floor, no edge4 writeback)
  - oracle_dict_spell_4b (lower bound on spelling Lambda bytes even with free word-start oracle)

Strictly TRAIN only (ids < 117). Prices using frozen UC MODEL.md constants:
  cycle = 0.2048 ns, 4-wide issue = Ir/4 * 0.2048, mispredict = 3.65 ns,
  L2 gather (MLP) = 1.33 ns, L2 dependent (MLP 1) = 2.87 ns,
  L3 (MLP-inclusive) = 4.45 ns, L3 dependent (MLP 1) = 14.0 ns,
  DRAM dependent = 87.8 ns, LL write line = 0.61 ns,
  x1 scale: r_x1 = 15.549 M (TRAIN r = 7,632,909 * 2.0371),
  Lambda_x1 = 37.39 M B (for ',').
"""
from __future__ import annotations

import json
import pathlib
import re
import subprocess
import sys

import os
BIN = pathlib.Path(os.environ["SMB_BIN"])
DATA = pathlib.Path(os.environ["UC_DATA"]) / "x1"
OUT_JSON = pathlib.Path(os.environ["SMB_OUT"])
SCR = pathlib.Path(os.environ["SMB_SCRATCH"])


def parse_cg(path: pathlib.Path, target_fn: str) -> dict:
    events = None
    for line in path.read_text().splitlines():
        if line.startswith("events:"):
            events = line.split()[1:]
            break
    assert events is not None
    ann = subprocess.check_output(["cg_annotate", "--auto=no", "--show-percs=no", "--threshold=0", str(path)], text=True)
    # Sum ALL matching lines in the "File:function summary" section (stops at "Function:file").
    in_section = False
    totals = [0] * len(events)
    matched = 0
    for line in ann.splitlines():
        if line.startswith("-- File:function summary"):
            in_section = True
            continue
        if in_section and line.startswith("-- Function:file"):
            break
        if in_section and line.startswith("  ") and not line.startswith("< ") and re.match(r"^\s*[\d,]+\s", line):
            parts = line.strip().split()
            name = " ".join(parts[len(events):])
            # Match exact function name (may include module prefix)
            if name == f"spi_math_basis_probe::{target_fn}" or name.endswith(f"::{target_fn}") or name == target_fn:
                nums = [int(p.replace(",", "")) for p in parts[:len(events)]]
                for i, v in enumerate(nums):
                    totals[i] += v
                matched += 1
    if matched == 0:
        raise RuntimeError(f"function {target_fn} not found in {path}")
    return dict(zip(events, totals))


def run_cg(mode: str, bid: int, reps: int, ll_spec: str, target_fn: str, tag: str) -> tuple[dict, str]:
    out_file = SCR / f"cg_{tag}_{mode}_{bid}.out"
    cmd = [
        "valgrind", "--tool=cachegrind",
        "--cache-sim=yes", "--branch-sim=yes",
        "--I1=32768,8,64", "--D1=32768,8,64",
        f"--LL={ll_spec}",
        f"--cachegrind-out-file={out_file}",
        str(BIN), mode, str(DATA), str(bid), str(reps),
    ]
    res = subprocess.run(cmd, capture_output=True, text=True, check=True)
    stdout_line = res.stdout.strip().splitlines()[-1]
    stats = parse_cg(out_file, target_fn)
    out_file.unlink(missing_ok=True)
    return stats, stdout_line


def main():
    # Use 6 evenly spaced TRAIN blocks (same sample style, ord < 117)
    spell_only = "--spell-only" in sys.argv
    bids = [int(x) for x in os.environ.get("SMB_BIDS", "0 20 40 60 80 100").split()]
    reps = int(os.environ.get("SMB_REPS", "5"))
    results = json.loads(OUT_JSON.read_text()) if (spell_only and OUT_JSON.exists()) else []
    if spell_only:
        results = [x for x in results if x["mode"] != "bench-spell"]
        modes = [("bench-spell", "oracle_dict_spell_4b", "Lambda")]
    else:
        modes = [
            ("bench-count", "f_order_count_pass", "r"),
            ("bench-merge", "compact_4b_merge", "r"),
            ("bench-spell", "oracle_dict_spell_4b", "Lambda"),
        ]
        extra = os.environ.get("SMB_MODES")
        if extra:
            modes = [tuple(m.split(":")) for m in extra.split()]
    for mode, fn, unit in modes:
        l2_rows, l3_rows = [], []
        tot_units = 0
        for bid in bids:
            s2, line = run_cg(mode, bid, reps, "262144,4,64", fn, "l2")
            s3, _ = run_cg(mode, bid, reps, "2097152,16,64", fn, "l3")
            m = re.search(rf"{unit}=(\d+)", line)
            u = int(m.group(1)) * reps
            tot_units += u
            l2_rows.append(s2)
            l3_rows.append(s3)
            print(f"{mode} bid={bid} {unit}={u//reps}: Ir/u={s2['Ir']/u:.2f} Bcm/u={s2['Bcm']/u:.4f} D1mr/u={s2['D1mr']/u:.4f} L2mr/u={s2['DLmr']/u:.4f} L3mr/u={s3['DLmr']/u:.4f}", flush=True)

        def agg(rows, key):
            return sum(x[key] for x in rows) / tot_units

        ir = agg(l2_rows, "Ir")
        bc = agg(l2_rows, "Bc")
        bcm = agg(l2_rows, "Bcm")
        d1mr = agg(l2_rows, "D1mr")
        d1mw = agg(l2_rows, "D1mw")
        l2mr = agg(l2_rows, "DLmr")
        l2mw = agg(l2_rows, "DLmw")
        l3mr = agg(l3_rows, "DLmr")
        l3mw = agg(l3_rows, "DLmw")

        # Price using frozen MODEL.md constants (central, MLP-inclusive vs dependent MLP-1)
        issue_ns = (ir / 4.0) * 0.2048
        bcm_ns = bcm * 3.65
        mem_mlp_ns = max(0.0, l2mr - l3mr) * 1.33 + l3mr * 4.45 + l3mw * 0.61
        mem_dep_ns = max(0.0, l2mr - l3mr) * 2.87 + l3mr * 14.0 + l3mw * 0.61
        entry = {
            "mode": mode,
            "fn": fn,
            "unit": unit,
            "bids": bids,
            "reps": reps,
            "tot_units": tot_units,
            "Ir": ir,
            "Bc": bc,
            "Bcm": bcm,
            "D1mr": d1mr,
            "D1mw": d1mw,
            "L2mr": l2mr,
            "L2mw": l2mw,
            "L3mr": l3mr,
            "L3mw": l3mw,
            "ns_issue_4w": issue_ns,
            "ns_bcm": bcm_ns,
            "ns_mem_mlp": mem_mlp_ns,
            "ns_mem_dep": mem_dep_ns,
            "ns_total_mlp": issue_ns + bcm_ns + mem_mlp_ns,
            "ns_total_dep": issue_ns + bcm_ns + mem_dep_ns,
        }
        results.append(entry)

    # Scale to x1 (MODEL.md / W1 / W2: r_x1 = 15.549 M, Lambda_x1 for ',' = 37.39 M B approx)
    OUT_JSON.parent.mkdir(parents=True, exist_ok=True)
    OUT_JSON.write_text(json.dumps(results, indent=2) + "\n")
    print(json.dumps(results, indent=2))


if __name__ == "__main__":
    main()
