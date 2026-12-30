#!/usr/bin/env python3
"""Deterministic Valgrind Cachegrind comparator (2M L3-share vs 16M roomy L3 + branch-sim).

Runs exact Cachegrind on 1W (--no-hash) for each arm on wikidata.bz2 and held-out
wikidata-h06.bz2, recording Ir, Dr, Dw, D1mr, D1mw, DLmr, DLmw, Bc, Bcm and the
exact 2 MiB vs 16 MiB L3 eviction cliff.
"""
from __future__ import annotations

import argparse
import json
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def parse_cg(path: Path) -> dict[str, int]:
    events: list[str] = []
    summary: list[int] = []
    for line in path.read_text().splitlines():
        if line.startswith("events:"):
            events = line.split()[1:]
        elif line.startswith("summary:"):
            summary = [int(x) for x in line.split()[1:]]
    return dict(zip(events, summary))


def run_cg(binary: Path, corpus: Path, ll_spec: str, out_file: Path) -> dict[str, int]:
    cmd = [
        "valgrind",
        "--tool=cachegrind",
        "--cache-sim=yes",
        "--branch-sim=yes",
        "--I1=32768,8,64",
        "--D1=32768,8,64",
        f"--LL={ll_spec}",
        f"--cachegrind-out-file={out_file}",
        str(binary),
        str(corpus),
        "1",
        "--no-hash",
    ]
    p = subprocess.run(cmd, capture_output=True, text=True, check=True)
    meta = json.loads(p.stdout.strip())
    assert not meta["fell_back"], f"Unexpected fallback under Cachegrind: {meta}"
    counts = parse_cg(out_file)
    counts["out_bytes"] = meta["out_bytes"]
    return counts


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--bin-root", default="/tmp/v0541-bins")
    ap.add_argument("--arms", default="base,c1,c2,c3a,c3b")
    ap.add_argument("--corpus", default="corpora/wikidata-h06.bz2")
    ap.add_argument("--out", default="")
    args = ap.parse_args()

    bin_root = Path(args.bin_root)
    arms = [a.strip() for a in args.arms.split(",") if a.strip()]
    corpus = ROOT / args.corpus

    results = {}
    with tempfile.TemporaryDirectory() as tmp:
        for arm in arms:
            b = bin_root / arm / "D"
            c2m = run_cg(b, corpus, "2097152,16,64", Path(tmp) / f"{arm}-2m.out")
            c16m = run_cg(b, corpus, "16777216,16,64", Path(tmp) / f"{arm}-16m.out")
            out_b = c2m["out_bytes"]
            cliff_w_b = (c2m["DLmw"] - c16m["DLmw"]) * 64
            cliff_r_b = (c2m["DLmr"] - c16m["DLmr"]) * 64
            results[arm] = {
                "Ir": c2m["Ir"],
                "Dr": c2m["Dr"],
                "Dw": c2m["Dw"],
                "D1mr": c2m["D1mr"],
                "D1mw": c2m["D1mw"],
                "Bcm": c2m["Bcm"],
                "DLmr_2m": c2m["DLmr"],
                "DLmw_2m": c2m["DLmw"],
                "DLmr_16m": c16m["DLmr"],
                "DLmw_16m": c16m["DLmw"],
                "cliff_w_mb": round(cliff_w_b / 1e6, 2),
                "cliff_r_mb": round(cliff_r_b / 1e6, 2),
                "cliff_w_bytes_per_out": round(cliff_w_b / out_b, 3),
                "out_bytes": out_b,
            }
            base = results[arms[0]]
            r = results[arm]
            ir_pct = 100.0 * (r["Ir"] - base["Ir"]) / base["Ir"]
            bcm_pct = 100.0 * (r["Bcm"] - base["Bcm"]) / base["Bcm"]
            d1mr_pct = 100.0 * (r["D1mr"] - base["D1mr"]) / base["D1mr"]
            print(
                f"{arm:6s}  Ir={r['Ir']/1e6:7.2f}M ({ir_pct:+5.2f}%)  "
                f"Bcm={r['Bcm']/1e3:6.1f}k ({bcm_pct:+5.2f}%)  "
                f"D1mr={r['D1mr']/1e6:5.2f}M ({d1mr_pct:+5.2f}%)  "
                f"2M_cliff_W={r['cliff_w_mb']:6.2f}MB ({r['cliff_w_bytes_per_out']:.3f} B/B)  "
                f"2M_cliff_R={r['cliff_r_mb']:5.2f}MB"
            )

    if args.out:
        out_path = Path(args.out)
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_text(json.dumps({"corpus": corpus.name, "arms": results}, indent=2) + "\n")
        print(f"Saved -> {out_path}")


if __name__ == "__main__":
    main()
