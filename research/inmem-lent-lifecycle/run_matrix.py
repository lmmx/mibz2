#!/usr/bin/env python3
"""Run interleaved fresh-process comparisons across matched probe binaries."""
import argparse
import json
import os
import statistics
import subprocess
import sys
from collections import defaultdict
from pathlib import Path


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--bin-dir", type=Path, required=True)
    ap.add_argument("--bins", required=True, help="comma-separated binary names")
    ap.add_argument("--modes", default="internal_endpoint,public_endpoint,internal_abhash,public_abhash")
    ap.add_argument("--conds", default="fresh,warm")
    ap.add_argument("--threads", default="4")
    ap.add_argument("--file", required=True)
    ap.add_argument("--repeat", type=int, default=4)
    ap.add_argument("--rounds", type=int, default=7)
    ap.add_argument("--out", type=Path, required=True)
    args = ap.parse_args()

    bins = [b.strip() for b in args.bins.split(",") if b.strip()]
    modes = [m.strip() for m in args.modes.split(",") if m.strip()]
    conds = [c.strip() for c in args.conds.split(",") if c.strip()]
    threads = [int(t.strip()) for t in args.threads.split(",") if t.strip()]
    hz = os.sysconf("SC_CLK_TCK")

    cells = [(b, m, c, t) for t in threads for c in conds for m in modes for b in bins]
    args.out.parent.mkdir(parents=True, exist_ok=True)
    rows = []
    hashes_by_verify = set()

    with args.out.open("w") as f:
        for r in range(args.rounds):
            # Rotate order per round to neutralize drift/thermal bias
            shift = r % len(cells)
            order = cells[shift:] + cells[:shift]
            if r % 2 == 1:
                order = list(reversed(order))
            for b, m, c, t in order:
                exe = args.bin_dir / b
                cmd = [str(exe), m, c, str(t), args.file, str(args.repeat), str(hz)]
                out = subprocess.check_output(cmd, text=True).strip()
                row = json.loads(out)
                row["bin"] = b
                row["round"] = r
                rows.append(row)
                hashes_by_verify.add(row["verify"])
                f.write(json.dumps(row) + "\n")
                f.flush()
            print(f"round {r+1}/{args.rounds} complete", flush=True)

    if len(hashes_by_verify) != 1:
        print(f"ERROR: mismatched verify hashes: {hashes_by_verify}", file=sys.stderr)
        return 1

    print(f"\nALL {len(rows)} RUNS VERIFIED IDENTICAL HASH: {next(iter(hashes_by_verify))}\n")
    grouped = defaultdict(list)
    for row in rows:
        grouped[(row["threads"], row["cond"], row["mode"], row["bin"])].append(row)

    print(f"{'T':>2} {'cond':<5} {'mode':<18} {'bin':<14} {'med_ms':>8} {'min_ms':>8} {'GB/s':>7} {'first_ms':>8} {'cons_ms':>8} {'drop_ms':>7} {'cpu_ms':>7} {'rss_KB':>8} {'minflt':>7} {'vcsw':>6} {'ncsw':>5} {'main':>5} {'hits':>5} {'miss':>4}")
    for key in sorted(grouped):
        t, c, m, b = key
        rs = grouped[key]
        med = lambda k: statistics.median(x[k] for x in rs)
        w = med("wall") * 1e3
        wmin = min(x["wall"] for x in rs) * 1e3
        gbs = med("gb_s")
        fb = med("first_buf_s") * 1e3
        cs = med("consumer_s") * 1e3
        ds = med("drop_s") * 1e3
        cpu = med("cpu") * 1e3
        rss = med("rss_kb")
        mf = med("minflt")
        vc = med("vol_csw")
        nc = med("invol_csw")
        md = med("main_dec")
        ph = med("pool_hits")
        pm = med("pool_misses")
        print(f"{t:>2} {c:<5} {m:<18} {b:<14} {w:8.2f} {wmin:8.2f} {gbs:7.3f} {fb:8.2f} {cs:8.2f} {ds:7.2f} {cpu:7.1f} {rss:8.0f} {mf:7.0f} {vc:6.0f} {nc:5.0f} {md:5.0f} {ph:5.0f} {pm:4.0f}")

    # Paired ratios for public vs internal and across bins vs master
    print("\n=== PAIRED MEDIAN RATIOS (wall) ===")
    for t in threads:
        for c in conds:
            for b in bins:
                ie = {x["round"]: x["wall"] for x in grouped[(t, c, "internal_endpoint", b)]}
                pe = {x["round"]: x["wall"] for x in grouped[(t, c, "public_endpoint", b)]}
                if ie and pe:
                    ratios = [pe[k] / ie[k] for k in sorted(set(ie) & set(pe))]
                    print(f"  T={t} {c:<5} {b:<14} public_endpoint / internal_endpoint = {statistics.median(ratios):.4f} (min={min(ratios):.4f}, max={max(ratios):.4f}, delta={(statistics.median([pe[k]-ie[k] for k in sorted(set(ie)&set(pe))])*1e3):+.2f} ms)")
            if "public_endpoint" in modes and "public_abhash" in modes:
                for b in bins:
                    pe = {x["round"]: x["wall"] for x in grouped[(t, c, "public_endpoint", b)]}
                    pa = {x["round"]: x["wall"] for x in grouped[(t, c, "public_abhash", b)]}
                    if pe and pa:
                        ratios = [pa[k] / pe[k] for k in sorted(set(pe) & set(pa))]
                        print(f"  T={t} {c:<5} {b:<14} public_abhash   / public_endpoint   = {statistics.median(ratios):.4f} (delta={(statistics.median([pa[k]-pe[k] for k in sorted(set(pe)&set(pa))])*1e3):+.2f} ms)")
            if "master" in bins:
                for m in modes:
                    base = {x["round"]: x["wall"] for x in grouped[(t, c, m, "master")]}
                    for b in bins:
                        if b == "master":
                            continue
                        cur = {x["round"]: x["wall"] for x in grouped[(t, c, m, b)]}
                        if base and cur:
                            ratios = [cur[k] / base[k] for k in sorted(set(base) & set(cur))]
                            print(f"  T={t} {c:<5} {m:<18} {b:<14} / master = {statistics.median(ratios):.4f} (delta={(statistics.median([cur[k]-base[k] for k in sorted(set(base)&set(cur))])*1e3):+.2f} ms)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
