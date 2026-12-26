"""Forecast arithmetic for the residency families re-priced with the replay (distinct-residency.md s6, FROZEN).

Inputs: out/replay-{x1,x1dense,distinct,x1huge,distincthuge}-imm.tsv and events (run.py), price.py classes.
Conversions: x1 m = 26,567,581 retained rows (MODEL s1), 1 ns a row = 26.57 ms x1; distinct DEV (60 blocks) holds
12,148,478 rows in 53,996,782 B, scaled to x1 volume by 3.8835, so 1 ns a row = 47.18 x1-eq ms and 1 ns/B = 209.70.
Chase per row is calibrated: replay price x (1.10 / replay x1 price) at each price end, so x1 equals MODEL s1's 1.10.
An L2-resident 12-lane chase costs turns/row x max(issue 0.255, rand_hop_l2_128k 10T 3.91 / 12 lanes) per row.
Usage: python3 ceilings.py
"""
import numpy as np
from price import load, cost, PRICE

X1_M, D_M, D_SCALE = 26_567_581, 12_148_478, 3.8835
D_EQ = D_M * D_SCALE / 1e6          # x1-eq ms per ns a row on distinct
X1_EQ = X1_M / 1e6                  # x1 ms per ns a row on x1
L2HOP = 3.91 / 12


def chase_row(ev, per, end):
    c, e = cost(per, ev, sorted(ev), "chase", end)
    return c / e


def per_row(ev, per, stream, level):
    """misses per retained row of a stream at a level (0 L2 hit, 1 L3 hit, 2 DRAM), counted as L2 misses for 1+2"""
    m = sum(ev[q]["m"] for q in ev)
    v = sum(per[(q, stream)] for q in ev)
    return (v[1] + v[2]) / m if level == "l2m" else v[2] / m


if __name__ == "__main__":
    d = {t: load(t, "imm", "L3_2M") for t in ("x1", "x1dense", "distinct", "x1huge", "distincthuge")}
    turns = {t: sum(ev[q]["turns"] for q in ev) / sum(ev[q]["m"] for q in ev) for t, (ev, _) in d.items()}
    print("chase, calibrated ns per retained row (central / lo / hi price ends)")
    cal = {}
    for t in ("x1", "x1dense", "distinct"):
        row = []
        for end in range(3):
            raw = chase_row(*d[t], end)
            row.append(raw * 1.10 / chase_row(*d["x1"], end))
        cal[t] = row
        res = turns[t] * max(0.255, L2HOP)
        print(f"  {t:9s} turns/row {turns[t]:.3f}  chase {row[0]:.3f} [{min(row):.3f}, {max(row):.3f}]"
              f"  L2-resident floor {res:.3f}  residency value {row[0] - res:.3f} [{min(row) - res:.3f}, {max(row) - res:.3f}]")
    rx = cal["x1"][0] - turns["x1"] * max(0.255, L2HOP)
    rd = cal["distinct"][0] - turns["distinct"] * max(0.255, L2HOP)
    print(f"free ceiling of perfect link residency: x1 {rx * X1_EQ:.1f} ms x1; distinct {rd * D_EQ:.1f} x1-eq ms"
          f" (one radix pass over m 4 B records at 2.9 ns = {2.9 * X1_EQ:.1f} ms x1 / {2.9 * D_EQ:.1f} x1-eq)")

    print("\nB1 phase-partitioned chase re-priced (W1 alternate-factorizations.md s3 form; crossing floors from its N1)")
    floors = {"x1": {128: 0.5721, 256: 0.3446}, "distinct": {128: 0.7068, 256: 0.5474}}
    for t, conv, name in (("x1", X1_EQ, "ms x1"), ("distinct", D_EQ, "x1-eq ms")):
        base = turns[t] * max(0.255, L2HOP)
        shipped = cal[t]
        for kib, f_res in ((128, (0.05, 0.0, 0.10)), (256, (0.15, 0.0, 0.25))):
            c = floors[t][kib]
            hop = [base + f_res[k] * PRICE["chase"][k][1] for k in range(3)]
            new_c = hop[0] + 0.10 + c * 2.0
            new_opt = base + 0.05 + c * 1.0
            new_pes = hop[0] + f_res[2] * 1.87 + 0.20 + c * 5.7
            print(f"  {t:9s} {kib} KiB slices: crossing {c:.4f}; new chase {new_c:.3f} [{new_opt:.3f}, {new_pes:.3f}] ns/row"
                  f" vs shipped {shipped[0]:.3f}; net {(shipped[0] - new_c) * conv - 0.05:+.1f}"
                  f" [{(min(shipped) - new_pes) * conv - 0.05:+.1f}, {(max(shipped) - new_opt) * conv - 0.05:+.1f}] {name};"
                  f" break-even park {(shipped[0] - hop[0] - 0.10) / c:.2f} ns")

    print("\nR1 bit-packed links (per-block rank + code widths, 30 bits on distinct, 29.5 on x1)")
    # capacity law fitted in marginal.py over 36 blocks: chase misses per row = a - b / S, S = links KiB
    a, b = 0.766, 42_548 * 4 / 1024          # misses/blk = a m - 42,548 -> per row a - 42,548/m = a - (42,548*4/1024)/S
    for t, conv, bits, mrow in (("x1", X1_EQ, 29.5, 111_470), ("distinct", D_EQ, 30.0, 202_474)):
        s4 = 4 * mrow / 1024
        sp = s4 * bits / 32
        dm = (a - b / s4) - (a - b / sp)
        wire = per_row(*d[t], "wire_e", "dram") * (1 - bits / 32)
        rem = [dm * PRICE["chase"][k][1] + wire * PRICE["store"][k][2] for k in range(3)]
        con = 0.256          # RMW of a u64 at bit offset (load L1 hit, shift, or, store): ~5 uops a row / 4-wide
        cons = (0.04, 0.24)  # per-hop offset arithmetic on the dependent chain over 12 lanes .. fully issue-bound
        print(f"  {t:9s} links {s4:.0f} -> {sp:.0f} KiB: chase misses/row -{dm:.4f}, wiring DRAM lines/row -{wire:.4f};"
              f" removed {rem[0] * conv:.2f} [{min(rem) * conv:.2f}, {max(rem) * conv:.2f}]; constructor {con * conv:.2f};"
              f" consumer {np.mean(cons) * conv:.2f} [{cons[0] * conv:.2f}, {cons[1] * conv:.2f}];"
              f" net {(rem[0] - con - np.mean(cons)) * conv:+.1f} [{(min(rem) - con - cons[1]) * conv:+.1f},"
              f" {(max(rem) - con - cons[0]) * conv:+.1f}]")

    print("\nR2 cliff lines (wiring + queue pushes + arena build DRAM lines at the 2 MiB share): free ceilings")
    for t, conv in (("x1", X1_EQ), ("distinct", D_EQ)):
        ev, per = d[t]
        m = sum(ev[q]["m"] for q in ev)
        lines = sum(per[(q, s)][2] for q in ev for s in ("wire_e", "q_push", "build")) / m
        print(f"  {t:9s} {lines:.4f} DRAM lines/row: at the frozen s4 CPU value 0.61 ns {lines * 0.61 * conv:.2f};"
              f" at the s1-calibrated 8.78 ns {lines * 8.78 * conv:.1f} (not creditable under s4)")

    print("\nR4 2 MiB pages for worker scratch (replay DR_FRAMES=huge vs 4 KiB random frames)")
    for t, th, conv in (("x1", "x1huge", X1_EQ), ("distinct", "distincthuge", D_EQ)):
        ch = per_row(*d[t], "chase", "l2m") - per_row(*d[th], "chase", "l2m")
        out = []
        for k in range(3):
            v = ch * PRICE["chase"][k][1]
            for s in ("wire_e", "q_push", "build"):
                v += (per_row(*d[t], s, "dram") - per_row(*d[th], s, "dram")) * PRICE["store"][k][2]
            out.append(v * conv)
        print(f"  {t:9s} chase L2 misses/row saved {ch:+.4f}; removed {out[0]:+.2f} [{min(out):+.2f}, {max(out):+.2f}]")
