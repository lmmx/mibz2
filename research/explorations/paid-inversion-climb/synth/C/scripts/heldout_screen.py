#!/usr/bin/env python3
"""Witness for synth/C/w-feed-w-distinct.md (climb w, feed item "cell distinct, run early").

What it computes (BUILD-FREE: numpy on the shared captures and recorded tables only):

 1. From the 16 exact captures (captures/load.py: 8 x1 blocks, 8 held-out "dev" blocks), per block:
    n, MTF/RLE2 symbols, run records r (maximal L runs, cross-checked against literal symbols),
    thin rows m, strips (L runs > 16), visits per byte, and the admission each path applies:
    the shipped two-tier cap (r/n bands 0.10 / 0.21 and Cap::dense m <= min(256,000, 0.27 n),
    strips <= 16,384) and #3940's MAX_LITERALS gate (literal symbols * 100 > max_len * 16 declines,
    3e28f5db src/runs/ranks.rs:25,193).
 2. From the census per-block TSVs (map/census-data/results/{x1,distinct-s20}-blocks.tsv):
    means of bytes a visit, literal share, 12-lane line reuse at 32 KiB / 256 KiB.
 3. The class-transfer law: for a stage-local saving, (held-out relative gain) / (x4 relative gain)
    = held-out stage share / x1 stage share. Shares are the measured c00 VM table (1 worker, output
    kept; research/composition-probes/unit-price-drift/results/stage-prices-and-arms.txt). On the i9
    the distinct call costs more per byte than on the VM (1.673x wall per byte vs 1.337x), so a
    compute stage's i9 transfer is lower by at most 1.337/1.673 if the extra lies outside it.
 4. Measured i9 pairs (x4 ratio, distinct ratio) and their transfer coefficient (1-d)/(1-x4).
 5. The chase's L2 penalty on held-out, a fill-buffer-bound latency model (UNKNOWN class: the L2
    and loaded-L3 latencies are assumptions, stated), calibrated to the i9's whole-chase price.
 6. The held-out cost ledger: held-out-only costs and their prior records, with the x1 saving each
    would have (all ~0), against the 10.58 ms bar.

Usage:  python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/heldout_screen.py
Pins:   captures MANIFEST under /home/user/scratch/pic/captures (load.py ROOT); source pin 10ffe9de12b6;
        #3940 head 3e28f5db. Output: a table on stdout and scripts/out/heldout_screen.json.
"""
import csv
import json
import pathlib
import sys

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
INV = HERE.parents[2]
sys.path.insert(0, str(INV / "captures"))
import load  # noqa: E402

MAX_LEN = 900_000          # Wikidata is bzip2 -9; b.max_len in 3e28f5db try_front
MAX_LITERALS = 16          # 3e28f5db src/runs/ranks.rs:25
LIMIT = 16                 # src/open.rs:2198 (thin run limit)
X1_BYTES = 209_697_662


def block_stats(B):
    n = int(B.n)
    L = np.asarray(B.L)
    syms = np.asarray(B.syms).astype(np.int64)
    eob = int(syms[-1])
    lits = int(np.count_nonzero((syms > 1) & (syms != eob)))
    edges = np.flatnonzero(L[1:] != L[:-1]) + 1
    starts = np.concatenate(([0], edges))
    lens = np.diff(np.concatenate((starts, [n])))
    r = int(lens.size)
    strips = int(np.count_nonzero(lens > LIMIT))
    m = int(B.meta["m"])
    gate_3940 = lits * 100 > MAX_LEN * MAX_LITERALS
    rn = r / n
    if rn < 1 / 64 or rn >= 0.21:
        shipped = "segmented(r/n)"
    elif rn < 0.10:
        shipped = "open-outright"
    else:
        dense_ok = m <= min(256_000, int(n * 27 / 100)) and B.meta["strips"] <= 16_384
        shipped = "open-within_cap" if dense_ok else "refused(within_cap)"
    return dict(tag=B.meta["tag"], idx=B.meta["idx"], n=n, nsym=int(syms.size), lits=lits, r=r,
                m=m, strips=strips, strips_meta=int(B.meta["strips"]), long=int(B.meta["long_words"]),
                litvis=int(B.meta["literal_visits"]), rn=rn, mn=m / n, mr=m / r,
                lit_over_maxlen=lits / MAX_LEN, gate_3940_declines=bool(gate_3940), shipped=shipped)


def census(path):
    rows = list(csv.DictReader(open(path), delimiter="\t"))
    f = lambda k: np.array([float(x[k]) for x in rows])
    n, m = f("n"), f("m")
    return dict(blocks=len(rows), n=float(n.sum()), m=float(m.sum()), bpv=float(n.sum() / m.sum()),
                lit_frac=float((f("lit_frac") * m).sum() / m.sum()),
                reuse32k=float((f("lane_reuse_32k") * m).sum() / m.sum()),
                reuse256k=float((f("lane_reuse_256k") * m).sum() / m.sum()),
                bands_per_n=float(f("bands").sum() / n.sum()), strips_per_n=float(f("strips").sum() / n.sum()),
                long_per_n=float(f("long_visits").sum() / n.sum()))


# c00 VM stage table (unit-price-drift results/stage-prices-and-arms.txt): stage -> (x1 ns/B, c00 ns/B)
STAGES = {
    "huff": (0.2600, 0.4142), "mtf": (0.2227, 0.3246), "inj": (0.0088, 0.0137), "pass1": (0.2492, 0.2954),
    "econ": (0.0970, 0.0833), "elim": (0.1703, 0.1764), "seal": (0.0837, 0.1064), "wire": (0.1072, 0.1515),
    "len": (0.0254, 0.0279), "chase": (0.1794, 0.2799), "emit": (0.4038, 0.4603), "wcap": (0.0067, 0.0923),
}
TOT_X1, TOT_D = 1.8165, 2.4278
# i9 per-byte call ratio, distinct-1200 against Wikidata x4, fresh first call at 10 workers
# (overnight/shared-cache-residual bundles: 232.2 ms for 853,199,974 B; 136.5 ms for 4 x 209,697,662 B)
I9_WALL_RATIO = (232.2 / 853_199_974) / (136.5 / (4 * X1_BYTES))

# measured i9 pairs: (x4 ratio, distinct ratio, class, source)
PAIRS = [
    ("#3940 front-ranks (default)", 0.960, 0.987, "per record (Pass 1 removed)",
     "frontier/deltas/2026-12-24-overnight-i9-readbacks.md:15-17"),
    ("#3940 front-ranks (jcc32)", 0.967, 0.988, "per record", "same"),
    ("#3923 stream-source-pool (default)", 0.754, 0.762, "overlap / scheduling", "same:22"),
    ("#3923 stream-source-pool (jcc32)", 0.776, 0.765, "overlap / scheduling", "same:22"),
    ("output reuse, later calls", 0.894, 0.923, "per byte (output memory)",
     "frontier/deltas/2026-12-22-output-reuse-i9-readback.md"),
    ("K1 chunked MPW 128k (default)", 0.9337, 0.9387, "per byte (first touch)",
     "frontier/deltas/2026-12-22-first-call-output-memory.md"),
    ("K1 chunked MPW 128k (jcc32)", 0.9479, 0.8931, "per byte (first touch)", "same"),
    ("direct prefault 128k", 0.9911, 1.0103, "per byte (first touch)",
     "frontier/deltas/2026-12-22-direct-prefault-128k-i9-readback.md"),
]


def chase_model(r_x1, r_d, lat_l2=16.0, lat_l3=70.0, fbs=12.0):
    """Fill-buffer-bound 12-lane chase: cycles a hop ~ mean L1-miss latency / outstanding misses.
    Only the ratio held-out / x1 is used; the absolute is calibrated to the i9 whole chase."""
    lat = lambda hit: hit * lat_l2 + (1 - hit) * lat_l3
    return lat(r_d) / lat(r_x1), lat(r_x1) / fbs, lat(r_d) / fbs


def main():
    out = {}
    stats = [block_stats(load.load(b)) for b in load.blocks()]
    out["blocks"] = stats
    print("== 1. captures: per block (r = maximal L runs; lits = literal MTF symbols)")
    print("tag  idx        n   nsym/n    r/n    m/n   m/r  strips  lits/max_len  #3940-gate  shipped")
    for s in stats:
        print(f"{s['tag']:4s} {s['idx']:4d} {s['n']:8d}  {s['nsym']/s['n']:.4f}  {s['rn']:.4f} {s['mn']:.4f} "
              f"{s['mr']:.3f} {s['strips']:6d}  {s['lit_over_maxlen']:.4f}  "
              f"{'DECLINE' if s['gate_3940_declines'] else 'attempt':8s}  {s['shipped']}")
    agg = {}
    for tag in ("x1", "dev"):
        ss = [s for s in stats if s["tag"] == tag]
        N = sum(s["n"] for s in ss)
        agg[tag] = {k: sum(s[k] for s in ss) / N for k in ("nsym", "r", "m", "strips", "long", "litvis")}
        agg[tag]["lits_vs_r"] = sum(s["lits"] for s in ss) / sum(s["r"] for s in ss)
        agg[tag]["declined_3940"] = sum(s["gate_3940_declines"] for s in ss)
    out["per_byte"] = agg
    print("\nper byte (8 blocks each)   x1        dev       dev/x1")
    for k in ("nsym", "r", "m", "strips", "long", "litvis"):
        print(f"  {k:8s}            {agg['x1'][k]:.5f}   {agg['dev'][k]:.5f}   {agg['dev'][k]/agg['x1'][k]:.3f}")
    print(f"  literal symbols / runs: x1 {agg['x1']['lits_vs_r']:.4f}, dev {agg['dev']['lits_vs_r']:.4f}")
    print(f"  #3940 MAX_LITERALS declines: x1 {agg['x1']['declined_3940']}/8, dev {agg['dev']['declined_3940']}/8")

    cx = census(INV / "map/census-data/results/x1-blocks.tsv")
    cd = census(INV / "map/census-data/results/distinct-s20-blocks.tsv")
    out["census"] = {"x1": cx, "distinct": cd}
    print("\n== 2. census (m-weighted)          x1        distinct")
    for k in ("blocks", "bpv", "lit_frac", "reuse32k", "reuse256k", "bands_per_n", "strips_per_n", "long_per_n"):
        print(f"  {k:12s}               {cx[k]:9.4f}  {cd[k]:9.4f}")

    print("\n== 3. class-transfer law, stage-local saving (held-out rel. gain / x1 rel. gain)")
    print("stage   x1 share  c00 share   VM transfer   i9 transfer if the i9 extra lies outside the stage")
    tl = {}
    for st, (a, b) in STAGES.items():
        sx, sd = a / TOT_X1, b / TOT_D
        vm = sd / sx
        i9 = (b / a) / I9_WALL_RATIO
        tl[st] = dict(x1_share=sx, d_share=sd, vm=vm, i9_lower=i9)
        print(f"  {st:6s} {100*sx:6.1f}%   {100*sd:6.1f}%      {vm:6.3f}        {i9:6.3f}")
    print(f"  (VM per-byte call ratio {TOT_D/TOT_X1:.3f}; i9 wall per-byte ratio {I9_WALL_RATIO:.3f})")
    out["transfer"] = tl

    print("\n== 4. measured i9 pairs: transfer T = (1 - distinct) / (1 - x4)")
    pr = []
    for name, x4, d, cls, src in PAIRS:
        T = (1 - d) / (1 - x4)
        pr.append(dict(name=name, x4=x4, distinct=d, T=T, cls=cls, src=src))
        print(f"  {name:36s} x4 {x4:.4f}  distinct {d:.4f}  T {T:6.3f}   {cls}")
    out["pairs"] = pr

    ratio, cx1, cd1 = chase_model(cx["reuse256k"], cd["reuse256k"])
    # i9 whole chase on x4: about 0.98 ns a hop including waits (L275 README); per visit x1 CPU 29.2 ms / m
    chase_x1_ns = 29.2e6 / 26_567_581
    m_d_x1eq = cd["m"] / cd["n"] * X1_BYTES            # held-out visits per x1 of bytes
    extra = (ratio - 1) * chase_x1_ns * m_d_x1eq / 1e6
    out["chase"] = dict(latency_ratio=ratio, cyc_hop_x1=cx1, cyc_hop_d=cd1, chase_x1_ns_visit=chase_x1_ns,
                        m_heldout_x1eq=m_d_x1eq, extra_ms_x1eq=extra)
    print("\n== 5. chase L2 penalty on held-out (fill-buffer model; UNKNOWN: L2 16 / loaded L3 70 cycles)")
    print(f"  256 KiB line reuse x1 {cx['reuse256k']:.4f}, distinct {cd['reuse256k']:.4f}; "
          f"mean L1-miss latency ratio {ratio:.3f}")
    print(f"  held-out visits per x1 of bytes {m_d_x1eq/1e6:.2f} M; chase x1 price {chase_x1_ns:.3f} ns a visit")
    print(f"  extra chase on held-out vs x1-price: {extra:.1f} ms x1-eq (0 on x4)")
    for l3 in (45.0, 100.0):
        rr, _, _ = chase_model(cx["reuse256k"], cd["reuse256k"], lat_l3=l3)
        print(f"    sensitivity L3 {l3:.0f} cycles: ratio {rr:.3f}, extra "
              f"{(rr-1)*chase_x1_ns*m_d_x1eq/1e6:.1f} ms x1-eq")

    heldout_call = 352.677 * I9_WALL_RATIO
    out["heldout_call_x1eq"] = heldout_call
    print("\n== 6. held-out leg arithmetic")
    print(f"  held-out call per x1 of bytes ~ {heldout_call:.0f} ms x1-eq; 2% (0.980) = {0.02*heldout_call:.1f} ms")
    for T in (0.33, 0.6, 0.8, 1.0, 1.2):
        print(f"  class transfer T {T:.2f}: held-out <= 0.980 needs x4 gain >= {2.0/T:.2f}%")
    # held-out-only costs measured on the VM (stage-prices-and-arms.txt)
    led = dict(c00_refused_share=106.9 / 855.0, d_refused_share=177.4 / 6221.4,
               c00_wcap_share=28.40 / 855.0, d_wcap_share=92.74 / 6221.4,
               d_arm1=0.9665, c00_arm1=0.8751, x1_arm1=0.9958)
    out["ledger"] = led
    print(f"  refused (fallback) share: c00 {100*led['c00_refused_share']:.1f}%, d.tsv {100*led['d_refused_share']:.2f}%")
    print(f"  within_cap share:         c00 {100*led['c00_wcap_share']:.1f}%, d.tsv {100*led['d_wcap_share']:.2f}%")
    print(f"  arm 1 (counting pass + 0.30 bound): c00 {led['c00_arm1']}, d.tsv {led['d_arm1']}, x1 {led['x1_arm1']}")
    (HERE / "out").mkdir(exist_ok=True)
    (HERE / "out" / "heldout_screen.json").write_text(json.dumps(out, indent=1, default=float))


if __name__ == "__main__":
    main()
