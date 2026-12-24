#!/usr/bin/env python3
"""wire_price.py (paid-inversion-climb, INV1 cell `wiring`): the in-situ wiring price and the charged
savings of W1 (dst-order line-complete wiring) and W2 (Links tail aliased over dead Syms + Runs).

Inputs (no build, no run):
  research/cost-map/results/i9-stage-counters.json  (#3718 bundle, v0.5.33 3271d52f, i9-10900K, Wikidata x4,
                                                     7 reps; stage `wiring`, roles `all`)
  synth/C/scripts/out/wire_census.txt, out/wire_alias.txt  (this cell's census RATIO lines, x1 tag)
  vocab/prices.md prices (ns, 10t): branch_miss 3.65, rand_hop_mlp_open_l2 1.33, rand_hop_mlp_open_l3 4.45,
                                    removed visit 2.17 (realistic), wire_band 8.65, wire_row 0.214.
Units: x1 = x4 / 4 (932 Open blocks x4 = 4 x 233); stage time = wall_ms_med of the stage, split by the
top-down shares of the same cell (PRICED from counters; the split itself is the PMU's, not a model).

    python3 wire_price.py
"""
import json
import re
from pathlib import Path

HERE = Path(__file__).resolve().parent
INV = HERE.parents[2]
REPO = INV.parents[2]
J = json.loads((REPO / "research/cost-map/results/i9-stage-counters.json").read_text())

BANDS_X1 = 827_858
M_X1 = 26_567_581
TABLE_WIRE = 13.312
BAR = 10.58
P = dict(mlp_l2=1.33, mlp_l3=4.45, visit=2.17, miss=3.65)


def ratios(name):
    for line in (HERE / "out" / name).read_text().splitlines():
        if line.startswith("RATIO x1"):
            return {k: float(v) for k, v in re.findall(r"(\w+)=([-\d.]+)", line)}
    raise SystemExit(f"no RATIO x1 in {name}")


def stage(build, route):
    w = J["builds"][build][route]["roles"]["all"]["stages"]["wiring"]
    ms = w["wall_ms_med"] / 4
    parts = {k: ms * w[f"{k}_pct"] / 100 for k in ("retiring", "bad_spec", "fe_bound", "be_bound")}
    return dict(ms=ms, cyc=w["cycles_med"], insns=w["insns_med"], brm=w["br_misses_med"], ipc=w["ipc"], **parts)


def main():
    out = {}
    for build in ("default", "jcc32"):
        for route in ("1t", "10t_stream", "10t_direct"):
            s = stage(build, route)
            out[(build, route)] = s
            print(f"{build:7s} {route:10s} ms_x1={s['ms']:6.2f} ret={s['retiring']:5.2f} bad={s['bad_spec']:5.2f} "
                  f"fe={s['fe_bound']:5.2f} be={s['be_bound']:5.2f} insns_x1={s['insns']/4/1e6:6.1f}M "
                  f"brm_x1={s['brm']/4/1e6:5.2f}M ipc={s['ipc']:.2f}")
    d, st = out[("default", "10t_direct")], out[("default", "10t_stream")]
    excess_be = d["be_bound"] - st["be_bound"]
    print(f"\nin-situ direct wiring {d['ms']:.2f} ms x1 vs table {TABLE_WIRE} (x{d['ms']/TABLE_WIRE:.3f}); "
          f"direct-stream: total {d['ms']-st['ms']:+.2f}, backend {excess_be:+.2f}, bad_spec "
          f"{d['bad_spec']-st['bad_spec']:+.2f}, insns {(d['insns']-st['insns'])/4/1e6:+.1f}M x1")
    print(f"per band: total {d['ms']*1e6/BANDS_X1:.2f} ns, backend {d['be_bound']*1e6/BANDS_X1:.2f} ns, "
          f"excess {excess_be*1e6/BANDS_X1:.2f} ns, mispredicts {d['brm']/4/BANDS_X1:.2f}; per row {d['ms']*1e6/M_X1:.3f} ns")
    budgets = dict(bands=d["ms"] - BAR, induced=10.766 + d["ms"] - BAR)
    print("corrected cell budgets (stage - bar): Bands+ThinQ->Links %.2f, Induced+ThinQ->Links %.2f" %
          (budgets["bands"], budgets["induced"]))

    C, A = ratios("wire_census.txt"), ratios("wire_alias.txt")
    # ---- W1: dst-order wiring. Saved: the backend excess (ceiling all of it, realistic half).
    # Charged on every band (the whole set): queue gathers at the L2-missing line rate of the dst-order
    # screen, a top-coordinate pass over the final nodes, a byte lookup per node, a chunk/epoch seek per
    # band, AA bucketing per AA band.
    nodes = BANDS_X1 * (1 - C["split_nodes"])
    w1 = {}
    for case, frac, hop, top, look, seek, aa in (("ceiling", 1.0, P["mlp_l2"], 1.0, 0.5, 0.5, 2.0),
                                                 ("realistic", 0.5, P["mlp_l3"], P["visit"], 2.0, 1.0, 4.0)):
        cost = (BANDS_X1 * C["dq_l2miss_band"] * hop + nodes * (top + look) + BANDS_X1 * seek
                + BANDS_X1 * C["aa"] * aa) / 1e6
        w1[case] = (frac * excess_be - cost, cost)
    print("\nW1 dst-order: queue L2-missing lines/band %.3f (k-order %.3f compulsory, sequential); "
          "Links L1-missing lines/band shipped %.3f -> dst-order %.3f sequential"
          % (C["dq_l2miss_band"], C["kq_l1miss_band"], C["ship_e_l1miss_band"], C["d_lines_band"]))
    for k, (s, c) in w1.items():
        print(f"  W1 {k}: charged {c:.2f} ms x1, saving {s:+.2f} ms x1")
    # ---- W2: alias. No added instruction. Saved: the covered share of the backend excess (ceiling: all
    # of the excess is tail RFOs and a covered line costs what a hot line costs; realistic: half the
    # excess is tail RFOs and a covered line keeps 30% of its stall), plus the arena lines beyond X.
    cov = A["cov256"]
    arena_ceiling, arena_real = 1.0, 0.3
    w2c = cov * excess_be + arena_ceiling
    w2r = 0.5 * cov * excess_be * 0.7 + arena_real
    tail_mb = A["tail_per_links"] * M_X1 * 4 / 1e6
    out_mb = J["source"]["out_bytes"] / 4 / 1e6
    dram = 2 * cov * tail_mb / out_mb
    print(f"\nW2 alias at X=256 KiB: tail {A['tail_per_links']:.3f} of Links, covered {cov:.3f} of tail; "
          f"saving ceiling {w2c:.2f}, realistic {w2r:.2f} ms x1 (0 added instructions)")
    print(f"  DRAM round trip removed if the scratch is refetched each block: {2*cov*tail_mb:.1f} MB x1 = "
          f"{dram:.3f} B/B of the 4.121 B/B call (-> {4.121-dram:.3f}); E2 traffic bound "
          f"{(4.121-dram)*838.8/33.9:.1f} ms wall (shipped 102.0)")
    print(f"\nM3 (AVX2 AA wiring, #3925 draft, recombination) bound for composition: retiring x0.402 and "
          f"bad_spec x0.608 (r7a Ir -59.8%, Bcm -39.2%): {d['retiring']*0.598 + d['bad_spec']*0.392:.2f} ms x1")


if __name__ == "__main__":
    main()
