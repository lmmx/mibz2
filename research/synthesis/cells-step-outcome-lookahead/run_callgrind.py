#!/usr/bin/env python3
"""Run deterministic Callgrind L1/L2 + branch simulation across all 12 T96 arms and emit TSV."""

import argparse
import re
import subprocess
import sys
from pathlib import Path

EAGER_ARMS = [
    "eager_splice_base",
    "eager_lookahead_exit",
    "eager_pipe_lookahead",
    "eager_branchless_word",
    "eager_branchless_step",
    "eager_branchless_hybrid",
]

LAZY_ARMS = [
    "lazy_splice_base",
    "lazy_lookahead_exit",
    "lazy_branchless_word",
    "lazy_branchless_tag",
    "lazy_branchless_fresh",
    "lazy_lookahead_tag",
    "lazy_lookahead_fresh",
]


def run_arm(bin_path: Path, data_path: Path, out_dir: Path, arm: str, every: int, min_rows: int):
    """Run deterministic Callgrind on one arm and return parsed event metrics."""
    cg_out = out_dir / f"cg_{arm}.out"
    cmd = [
        "valgrind",
        "--tool=callgrind",
        "--dump-instr=yes",
        "--collect-atstart=no",
        "--toggle-collect=*induce_*",
        "--cache-sim=yes",
        "--branch-sim=yes",
        "--I1=32768,8,64",
        "--D1=32768,8,64",
        "--LL=262144,4,64",
        f"--callgrind-out-file={cg_out}",
        str(bin_path),
        "callgrind-target",
        arm,
        str(data_path),
        str(every),
        str(min_rows),
    ]
    proc = subprocess.run(cmd, text=True, capture_output=True, check=True)
    combined = proc.stdout + "\n" + proc.stderr
    m_ev = re.search(r"Events\s*:\s*(.+)", combined)
    m_co = re.search(r"Collected\s*:\s*(.+)", combined)
    m_cells = re.search(r"cells=(\d+)\s+fold=(\d+)", combined)
    if not (m_ev and m_co and m_cells):
        print(combined, file=sys.stderr)
        raise RuntimeError(f"failed to parse callgrind output for {arm}")
    ev_names = m_ev.group(1).split()
    ev_vals = [int(x) for x in m_co.group(1).split()]
    metrics = dict(zip(ev_names, ev_vals))
    metrics["cells"] = int(m_cells.group(1))
    metrics["fold"] = int(m_cells.group(2))
    metrics["cg_out"] = str(cg_out)
    return metrics


def main():
    """CLI entry point for running Callgrind across all T96 arms."""
    ap = argparse.ArgumentParser()
    ap.add_argument("binary", type=Path)
    ap.add_argument("data_path", type=Path)
    ap.add_argument("out_dir", type=Path)
    ap.add_argument("tsv_out", type=Path)
    ap.add_argument("--every", type=int, default=10)
    ap.add_argument("--min-rows", type=int, default=65536)
    args = ap.parse_args()

    args.out_dir.mkdir(parents=True, exist_ok=True)
    args.tsv_out.parent.mkdir(parents=True, exist_ok=True)

    rows = []
    for family, arms in [("eager", EAGER_ARMS), ("lazy", LAZY_ARMS)]:
        base = None
        for arm in arms:
            m = run_arm(args.binary, args.data_path, args.out_dir, arm, args.every, args.min_rows)
            if base is None:
                base = m
            else:
                assert m["cells"] == base["cells"], f"{arm} cells mismatch"
                assert m["fold"] == base["fold"], f"{arm} fold mismatch"
            ir_r = m["Ir"] / base["Ir"]
            dr_r = m["Dr"] / base["Dr"]
            dw_r = m["Dw"] / base["Dw"]
            d1mr_r = m["D1mr"] / base["D1mr"]
            d1mw_r = m["D1mw"] / base["D1mw"]
            dlmr_r = m["DLmr"] / base["DLmr"]
            dlmw_r = m["DLmw"] / base["DLmw"]
            bc_r = m["Bc"] / base["Bc"]
            bcm_r = m["Bcm"] / base["Bcm"]
            gate = (
                "BASE"
                if arm == arms[0]
                else (
                    "PASS"
                    if (bcm_r <= 0.80 and ir_r <= 1.05)
                    else "MIXED"
                    if (bcm_r < 1.00 and ir_r <= 1.05) or (bcm_r <= 0.80 and ir_r > 1.05)
                    else "FAIL"
                )
            )
            print(
                f"[{family}] {arm:<24} Ir={m['Ir']:>11d} ({ir_r:.4f}x) "
                f"Bc={m['Bc']:>10d} ({bc_r:.4f}x) Bcm={m['Bcm']:>9d} ({bcm_r:.4f}x) "
                f"D1mr={d1mr_r:.4f}x D1mw={d1mw_r:.4f}x DLmr={dlmr_r:.4f}x DLmw={dlmw_r:.4f}x  [{gate}]",
                flush=True,
            )
            rows.append(
                (
                    family,
                    arm,
                    m,
                    ir_r,
                    dr_r,
                    dw_r,
                    d1mr_r,
                    d1mw_r,
                    dlmr_r,
                    dlmw_r,
                    bc_r,
                    bcm_r,
                    gate,
                )
            )

    with open(args.tsv_out, "w") as f:
        f.write(
            "family\tarm\tcells\tIr\tIr_per_cell\tIr_ratio\tDr\tDr_ratio\tDw\tDw_ratio\t"
            "D1mr\tD1mr_ratio\tD1mw\tD1mw_ratio\tDLmr\tDLmr_ratio\tDLmw\tDLmw_ratio\t"
            "Bc\tBc_ratio\tBcm\tBcm_ratio\tgate\n"
        )
        for (
            family,
            arm,
            m,
            ir_r,
            dr_r,
            dw_r,
            d1mr_r,
            d1mw_r,
            dlmr_r,
            dlmw_r,
            bc_r,
            bcm_r,
            gate,
        ) in rows:
            f.write(
                f"{family}\t{arm}\t{m['cells']}\t{m['Ir']}\t{m['Ir'] / m['cells']:.4f}\t{ir_r:.5f}\t"
                f"{m['Dr']}\t{dr_r:.5f}\t{m['Dw']}\t{dw_r:.5f}\t"
                f"{m['D1mr']}\t{d1mr_r:.5f}\t{m['D1mw']}\t{d1mw_r:.5f}\t"
                f"{m['DLmr']}\t{dlmr_r:.5f}\t{m['DLmw']}\t{dlmw_r:.5f}\t"
                f"{m['Bc']}\t{bc_r:.5f}\t{m['Bcm']}\t{bcm_r:.5f}\t{gate}\n"
            )


if __name__ == "__main__":
    main()
