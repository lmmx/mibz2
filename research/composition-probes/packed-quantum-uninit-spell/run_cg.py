#!/usr/bin/env python3
"""Deterministic Callgrind attribution on `w00.bz2` (incremental TSV flush per arm)."""

import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
RESULTS = HERE / "results"
RESULTS.mkdir(exist_ok=True)

STOCK_BIN = ROOT / "target/pq-target-stock/release/examples/pq_driver"
MULTI_BIN = ROOT / "target/pq-target-multi/release/examples/pq_driver"
W00 = ROOT / "target/corpora/w00.bz2"

DECISIVE_ARMS = [
    "stock",
    "u",
    "p",
    "p_safe",
    "s",
    "sd",
    "w",
    "o",
    "u_sd",
    "p_u",
    "w_u_s",
    "p_u_s",
    "p_u_sd",
    "p_u_s_o",
    "p_u_sd_o",
]


def parse_cg(cg_out: Path) -> dict[str, int]:
    events = summary = None
    for ln in cg_out.read_text().splitlines():
        if ln.startswith("events:"):
            events = ln.split(":", 1)[1].strip().split()
        elif ln.startswith("summary:"):
            summary = [int(x) for x in ln.split(":", 1)[1].strip().split()]
    assert events and summary and len(events) == len(summary)
    return dict(zip(events, summary))


def main() -> None:
    route = sys.argv[1]  # pool_lent or whole
    arms = sys.argv[2:] or DECISIVE_ARMS
    threads, workers = ("3", "1") if route == "pool_lent" else ("1", "auto")
    out_tsv = RESULTS / f"callgrind_{route}_w00.tsv"
    tmp_cg = ROOT / f"target/pq-probe/cg_{route}.out"
    cols = ["Ir", "Dr", "Dw", "D1mr", "D1mw", "DLmr", "DLmw", "Bcm", "Bi"]

    with out_tsv.open("w") as f:
        f.write("arm\t" + "\t".join(cols) + "\n")
        f.flush()
        stock_m = None
        for arm in arms:
            if tmp_cg.exists():
                tmp_cg.unlink()
            b = str(STOCK_BIN if arm == "stock" else MULTI_BIN)
            subprocess.run(
                [
                    "valgrind",
                    "--tool=callgrind",
                    "--cache-sim=yes",
                    "--branch-sim=yes",
                    "--I1=32768,8,64",
                    "--D1=32768,8,64",
                    "--LL=2097152,16,64",
                    f"--callgrind-out-file={tmp_cg}",
                    b,
                    arm,
                    "bench",
                    route,
                    str(W00),
                    threads,
                    workers,
                ],
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
                check=True,
            )
            m = parse_cg(tmp_cg)
            if stock_m is None:
                stock_m = m
            d_ir = (m["Ir"] / stock_m["Ir"] - 1.0) * 100.0
            d_dw = (m["Dw"] / stock_m["Dw"] - 1.0) * 100.0
            d_d1mr = (m["D1mr"] / stock_m["D1mr"] - 1.0) * 100.0
            d_d1mw = (m["D1mw"] / stock_m["D1mw"] - 1.0) * 100.0
            print(
                f"[{route}] {arm:10s} Ir={m['Ir']/1e6:7.2f}M ({d_ir:+6.2f}%) "
                f"Dr={m['Dr']/1e6:6.2f}M Dw={m['Dw']/1e6:6.2f}M ({d_dw:+6.2f}%) "
                f"D1mr={m['D1mr']/1e3:6.1f}K ({d_d1mr:+5.1f}%) D1mw={m['D1mw']/1e3:6.1f}K ({d_d1mw:+5.1f}%) "
                f"DLmw={m['DLmw']/1e3:5.1f}K Bcm={m['Bcm']/1e3:6.1f}K Bi={m['Bi']/1e3:5.1f}K",
                flush=True,
            )
            f.write(arm + "\t" + "\t".join(str(m[c]) for c in cols) + "\n")
            f.flush()


if __name__ == "__main__":
    main()
