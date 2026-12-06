#!/usr/bin/env python3
"""Frozen analysis (PROTOCOL.md): paired per-round ratios, bootstrap 95% intervals, A/A VOID
check, step attribution on wikidata, text guard. Usage: analyze.py DATA_DIR"""

import csv, math, random, statistics, sys
from collections import defaultdict
from pathlib import Path

STEPS = ["ship_reader", "ship_cells", "ship_open", "C1_2391", "U10_ovl_clamped_aos4_L16"]
LADDER = [
    "ship_reader",
    "ship_cells",
    "ship_open",
    "C1_2391",
    "C2_2483_hdr",
    "C3_2485_m3_ovl",
    "C4_2487_v7_smart",
    "A2_stride_clamp_k8",
    "A3b_u128_aos4",
    "U6_unified_aos4_smart_L16",
    "U9_ovl_clamped_aos6_L16",
    "U10_ovl_clamped_aos4_L16",
]


def load(p):
    wall, hwm, hashes = defaultdict(dict), defaultdict(list), defaultdict(set)
    for r in csv.DictReader(open(p), delimiter="\t"):
        wall[r["arm"]][int(r["round"])] = int(r["wall_ns"])
        hwm[r["arm"]].append(int(r["vmhwm_kib"]))
        hashes[r["bytes"]].add(r["hash"])
    return wall, hwm, hashes


def ratio(wall, a, b, rng):
    rs = [wall[b][k] / wall[a][k] for k in sorted(wall[a]) if k in wall[b]]
    med = statistics.median(rs)
    boots = sorted(statistics.median(rng.choices(rs, k=len(rs))) for _ in range(10000))
    return med, boots[249], boots[9749], rs


def main():
    d = Path(sys.argv[1])
    out = []
    for corpus in ["wikidata", "text", "runs"]:
        p = d / f"{corpus}.tsv"
        if not p.exists():
            continue
        wall, hwm, hashes = load(p)
        rng = random.Random(1)
        out.append(f"## {corpus}")
        out.append(f"output hashes per byte count: { {k: len(v) for k, v in hashes.items()} }")
        _, _, _, aa = ratio(wall, "ship_reader", "ship_cells", rng)
        spread = max(aa) / min(aa)
        void = spread > 1.25
        out.append(
            f"A/A proxy (ship_cells/ship_reader) spread {spread:.4f}: {'VOID' if void else 'valid'}"
        )
        out.append(
            "| arm | median wall ms | /ship_reader [95%] | vs previous rung [95%] | VmHWM MiB | /ship_reader |"
        )
        out.append("|---|---:|---:|---:|---:|---:|")
        base_h = statistics.median(hwm["ship_reader"])
        prev = None
        for arm in LADDER:
            if arm not in wall:
                continue
            m = statistics.median(wall[arm].values()) / 1e6
            r0 = ratio(wall, "ship_reader", arm, rng)
            rp = ratio(wall, prev, arm, rng) if prev else None
            h = statistics.median(hwm[arm])
            out.append(
                f"| `{arm}` | {m:.1f} | {r0[0]:.4f} [{r0[1]:.4f}, {r0[2]:.4f}] | "
                + (f"{rp[0]:.4f} [{rp[1]:.4f}, {rp[2]:.4f}]" if rp else "-")
                + f" | {h / 1024:.1f} | {h / base_h:.3f} |"
            )
            prev = arm
        out.append("")
        out.append("Steps (frozen attribution):")
        tot = math.log(ratio(wall, STEPS[0], STEPS[-1], rng)[0])
        for a, b in zip(STEPS, STEPS[1:]):
            med, lo, hi, _ = ratio(wall, a, b, rng)
            material = (hi < 1 or lo > 1) and abs(med - 1) >= 0.02
            share = math.log(med) / tot if tot else float("nan")
            out.append(
                f"- {a} -> {b}: {med:.4f} [{lo:.4f}, {hi:.4f}] "
                f"{'MATERIAL' if material else 'not material'}; share of log gap {share:+.1%}"
            )
        out.append(f"- total ship_reader -> U10: {math.exp(tot):.4f}")
        out.append("")
    text = "\n".join(out)
    print(text)
    (d / "analysis.md").write_text(text + "\n")


if __name__ == "__main__":
    main()
