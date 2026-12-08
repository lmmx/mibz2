#!/usr/bin/env python3
"""Cold readback for synthesis pass 49.

Re-reads:
1. Extracted i9 PMU bundle `origin/evidence` 60b963b4 (`text-walk-snoop/run-20261130T102024Z`)
   passed via `--snoop-dir DIR` (checks SHA-256 against `.sha256` if `--tarball` is given).
2. `docs/notebook/2026-11-30-explore-lanes-rss-mode-timing/cells.jsonl` (cold quartile check).
"""

import argparse
import hashlib
import json
import os
import statistics
import sys


def sha256_file(path):
    """Return the hex SHA-256 digest of a file."""
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def analyse_snoop(snoop_dir, tarball=None):
    """Summarise the extracted text-walk-snoop PMU bundle cold."""
    print("=== 1. text-walk-snoop (origin/evidence 60b963b4) ===")
    if tarball:
        got = sha256_file(tarball)
        sidecar = tarball + ".sha256"
        want = open(sidecar).read().split()[0] if os.path.exists(sidecar) else None
        print(f"tarball sha256: {got} (matches sidecar: {got == want})")
    commit = open(os.path.join(snoop_dir, "commit.txt")).read().strip()
    outcome = open(os.path.join(snoop_dir, "outcome.txt")).read().strip()
    print(f"commit: {commit}")
    print(f"bundle outcome: {outcome}")

    rows = [json.loads(l) for l in open(os.path.join(snoop_dir, "counters.jsonl"))]
    by = {(r["arm"], r["threads"], r["rep"], r["group"]): r for r in rows}
    outputs = {(r["out"], r["hash"]) for r in rows}
    print(f"rows: {len(rows)}, distinct (out, hash): {sorted(outputs)}")

    # Group 4 identity check: load_l3_hit (0xD1/0x04) vs xsnp_none (0xD2/0x08)
    g4_eq = sum(
        1
        for k, r in by.items()
        if k[3] == 4 and r["counts"]["load_l3_hit"][0] == r["counts"]["xsnp_none"][0]
    )
    g4_tot = sum(1 for k in by if k[3] == 4)
    print(f"group 4 load_l3_hit == xsnp_none exact matches: {g4_eq}/{g4_tot}")

    print("\nPer-cell medians (12 reps; counts per output byte unless noted):")
    header = (
        f"{'arm':16s} {'T':>2s} {'wall_ms':>8s} {'GHz':>6s} {'IPC':>6s} "
        f"{'cyc/B':>7s} {'st_tot':>7s} {'st_mem':>7s} {'st_l3':>6s} {'non_l3':>7s} "
        f"{'L1Dm':>6s} {'L2m':>6s} {'DDR':>6s} {'DDR/L2m':>7s} "
        f"{'L2h+L3h+LLCm':>12s} {'lat_cyc':>8s} {'snoop_h':>8s}"
    )
    print(header)
    for arm in ("mibz2-occ-6-24", "mibz2-occ-8-32"):
        for t in (8, 10):
            out = by[(arm, t, 0, 0)]["out"]
            wall_ms = statistics.median(
                statistics.median(by[(arm, t, r, g)]["wall"] for g in range(8)) * 1000
                for r in range(12)
            )
            ghz = statistics.median(
                by[(arm, t, r, 3)]["counts"]["cycles"][0]
                / (by[(arm, t, r, 3)]["counts"]["task-clock"][0] * 1e6)
                for r in range(12)
            )
            ipc = statistics.median(
                by[(arm, t, r, 0)]["counts"]["instructions"][0]
                / by[(arm, t, r, 0)]["counts"]["cycles"][0]
                for r in range(12)
            )
            cyc = statistics.median(
                by[(arm, t, r, 2)]["counts"]["cycles"][0] / out for r in range(12)
            )
            st_tot = statistics.median(
                by[(arm, t, r, 2)]["counts"]["cycle_activity.stalls_total"][0] / out
                for r in range(12)
            )
            st_mem = statistics.median(
                by[(arm, t, r, 2)]["counts"]["cycle_activity.stalls_mem_any"][0] / out
                for r in range(12)
            )
            st_l3 = statistics.median(
                by[(arm, t, r, 2)]["counts"]["cycle_activity.stalls_l3_miss"][0] / out
                for r in range(12)
            )
            non_l3 = st_mem - st_l3
            l1m = statistics.median(
                by[(arm, t, r, 1)]["counts"]["L1-dcache-load-misses"][0] / out for r in range(12)
            )
            llcm = statistics.median(
                by[(arm, t, r, 1)]["counts"]["LLC-load-misses"][0] / out for r in range(12)
            )
            l2m = statistics.median(
                by[(arm, t, r, 7)]["counts"]["l2_miss"][0] / out for r in range(12)
            )
            ddr = statistics.median(
                by[(arm, t, r, 6)]["counts"]["offcore_ddr"][0] / out for r in range(12)
            )
            lat = statistics.median(
                by[(arm, t, r, 6)]["counts"]["offcore_ddr_occupancy"][0]
                / by[(arm, t, r, 6)]["counts"]["offcore_ddr"][0]
                for r in range(12)
            )
            l2h = statistics.median(
                by[(arm, t, r, 4)]["counts"]["load_l2_hit"][0] / out for r in range(12)
            )
            l3h = statistics.median(
                by[(arm, t, r, 4)]["counts"]["load_l3_hit"][0] / out for r in range(12)
            )
            snh = statistics.median(
                (
                    by[(arm, t, r, 5)]["counts"]["xsnp_hit"][0]
                    + by[(arm, t, r, 5)]["counts"]["xsnp_hitm"][0]
                )
                / out
                for r in range(12)
            )
            acct = l2h + l3h + llcm
            print(
                f"{arm:16s} {t:2d} {wall_ms:8.2f} {ghz:6.3f} {ipc:6.3f} "
                f"{cyc:7.2f} {st_tot:7.2f} {st_mem:7.2f} {st_l3:6.2f} {non_l3:7.2f} "
                f"{l1m:6.4f} {l2m:6.4f} {ddr:6.4f} {ddr / l2m:6.1%} "
                f"{acct:6.4f} ({acct / l1m:4.1%}) {lat:8.1f} {snh:8.5f}"
            )

    print("\nPaired 10-core / 8-core wall ratios (rep medians across 8 groups):")
    for arm in ("mibz2-occ-6-24", "mibz2-occ-8-32"):
        w8 = [statistics.median(by[(arm, 8, r, g)]["wall"] for g in range(8)) for r in range(12)]
        w10 = [statistics.median(by[(arm, 10, r, g)]["wall"] for g in range(8)) for r in range(12)]
        rats = [b / a for a, b in zip(w8, w10)]
        print(
            f"  {arm}: median {statistics.median(rats):.4f} "
            f"(range [{min(rats):.4f}, {max(rats):.4f}], {sum(x > 1 for x in rats)}/12 > 1)"
        )

    # Added cycle decomposition on 8-32 (10 vs 8 cores)
    out = by[("mibz2-occ-8-32", 8, 0, 0)]["out"]

    def med_g2(t, ev):
        return statistics.median(
            by[("mibz2-occ-8-32", t, r, 2)]["counts"][ev][0] / out for r in range(12)
        )

    d_cyc = med_g2(10, "cycles") - med_g2(8, "cycles")
    d_tot = med_g2(10, "cycle_activity.stalls_total") - med_g2(8, "cycle_activity.stalls_total")
    d_mem = med_g2(10, "cycle_activity.stalls_mem_any") - med_g2(8, "cycle_activity.stalls_mem_any")
    d_l3 = med_g2(10, "cycle_activity.stalls_l3_miss") - med_g2(8, "cycle_activity.stalls_l3_miss")
    d_nonl3 = d_mem - d_l3
    d_nonmem = d_tot - d_mem
    print(f"\n8-32 added cycles/B (group 2, 10 vs 8 cores): +{d_cyc:.2f}")
    print(f"  stalls_total:            +{d_tot:.2f} ({d_tot / d_cyc:.1%})")
    print(f"  stalls_mem_any:          +{d_mem:.2f} ({d_mem / d_cyc:.1%})")
    print(f"    of which non-L3 mem:   +{d_nonl3:.2f} ({d_nonl3 / d_cyc:.1%})")
    print(f"    of which L3-miss:      +{d_l3:.2f} ({d_l3 / d_cyc:.1%})")
    print(f"  stalls_total - mem_any:  +{d_nonmem:.2f} ({d_nonmem / d_cyc:.1%})")


def analyse_lanes_rss(cells_path):
    """Summarise RSS quartiles from explore-lanes-rss-mode-timing cells."""
    print("\n=== 2. explore-lanes-rss-mode-timing (e4f3bd9e) ===")
    rows = [json.loads(l) for l in open(cells_path)]
    print(f"rows: {len(rows)}, distinct 64-bit hashes: {sorted({r['hash'] for r in rows})}")
    for arm, drain in (("base", "fast"), ("lanes", "fast"), ("base", "slow"), ("lanes", "slow")):
        rss = sorted(r["rss_kb"] for r in rows if r["arm"] == arm and r["drain"] == drain)
        med = statistics.median(rss)
        print(
            f"  {arm:5s} {drain:4s}: n={len(rss)} min={rss[0]} q25={rss[6]} "
            f"med={med:.0f} q75={rss[18]} max={rss[-1]}"
        )


def main():
    """Run both pass 49 cold readbacks."""
    ap = argparse.ArgumentParser()
    ap.add_argument("--snoop-dir", required=True)
    ap.add_argument("--tarball")
    ap.add_argument(
        "--lanes-cells",
        default="docs/notebook/2026-11-30-explore-lanes-rss-mode-timing/cells.jsonl",
    )
    args = ap.parse_args()
    analyse_snoop(args.snoop_dir, args.tarball)
    analyse_lanes_rss(args.lanes_cells)


if __name__ == "__main__":
    sys.exit(main() or 0)
