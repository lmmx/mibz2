#!/usr/bin/env python3
"""Order-balanced paired A/B benchmark for C4 fresh whole-output arms."""
import argparse, statistics, subprocess, sys
from pathlib import Path

CACHE = Path("/home/antigravity/.cache/mibz2-corpora")

SUITES = {
    "quick": [
        ("wikidata-x1", CACHE / "wikidata-x1.bz2", [1, 4], 7),
        ("distinct-c00", CACHE / "distinct-c00.bz2", [1, 4], 5),
        ("repetitive-open", CACHE / "repetitive-open.bz2", [4], 7),
    ],
    "full": [
        ("wikidata-x1", CACHE / "wikidata-x1.bz2", [1, 2, 4, 8], 9),
        ("wikidata-x4", CACHE / "wikidata-x4.bz2", [1, 2, 4, 8], 5),
        ("distinct-c00", CACHE / "distinct-c00.bz2", [1, 2, 4, 8], 7),
        ("repetitive-open", CACHE / "repetitive-open.bz2", [1, 4], 7),
        ("repetitive-json", CACHE / "repetitive-json.bz2", [1, 4], 7),
        ("repetitive-runs", CACHE / "repetitive-runs.bz2", [1, 4], 7),
        ("distinct-prose", CACHE / "distinct-prose.bz2", [1, 4], 7),
    ],
}

def run_one(exe: str, path: Path, w: int):
    out = subprocess.check_output([exe, str(path), str(w), "1", "--warmup", "1"], text=True)
    line = out.strip().splitlines()[-1]
    d = dict(tok.split("=") for tok in line.split())
    return (
        float(d["wall_ms"]),
        float(d["user_ms"]),
        float(d["sys_ms"]),
        int(d["rss_kb"]),
        d["fell_back"],
        int(d["bytes"]),
        d["hash"],
    )

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("base_exe")
    ap.add_argument("cand_exe")
    ap.add_argument("--suite", choices=list(SUITES), default="quick")
    ap.add_argument("--label", default="cand/base")
    args = ap.parse_args()

    print(f"=== PAIRED A/B ({args.label}, suite={args.suite}) ===")
    print(f"{'corpus':16s} {'W':>2s} {'base_ms':>8s} {'cand_ms':>8s} {'wall_r':>7s} {'[min, max]':>15s} {'cpu_r':>6s} {'rss_b':>6s} {'rss_c':>6s} {'wins':>5s}")
    for name, path, ws, rounds in SUITES[args.suite]:
        for w in ws:
            ratios = []
            b_walls, c_walls = [], []
            b_cpus, c_cpus = [], []
            b_rss, c_rss = [], []
            for r in range(rounds):
                if r % 2 == 0:
                    b = run_one(args.base_exe, path, w)
                    c = run_one(args.cand_exe, path, w)
                else:
                    c = run_one(args.cand_exe, path, w)
                    b = run_one(args.base_exe, path, w)
                assert b[6] == c[6] and b[5] == c[5], f"HASH MISMATCH {name} W={w}: base={b} cand={c}"
                assert b[4] == "false" and c[4] == "false", f"FELL BACK {name} W={w}: base={b[4]} cand={c[4]}"
                b_walls.append(b[0]); c_walls.append(c[0])
                b_cpus.append(b[1] + b[2]); c_cpus.append(c[1] + c[2])
                b_rss.append(b[3]); c_rss.append(c[3])
                ratios.append(c[0] / b[0])
            rm = statistics.median(ratios)
            rmin, rmax = min(ratios), max(ratios)
            bw, cw = statistics.median(b_walls), statistics.median(c_walls)
            bc, cc = statistics.median(b_cpus), statistics.median(c_cpus)
            cpu_r = cc / bc if bc > 0 else 1.0
            wins = sum(1 for x in ratios if x < 1.0)
            print(
                f"{name:16s} {w:2d} {bw:8.2f} {cw:8.2f} {rm:7.4f} [{rmin:.4f},{rmax:.4f}] {cpu_r:6.3f} {max(b_rss)/1024:6.1f} {max(c_rss)/1024:6.1f} {wins:2d}/{rounds}"
            )
            sys.stdout.flush()

if __name__ == "__main__":
    main()
