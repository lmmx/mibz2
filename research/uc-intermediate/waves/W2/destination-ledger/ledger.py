#!/usr/bin/env python3
"""Destination feasibility ledger: arithmetic only (no captures read here; counts come from units.py, lz_repro.py,
anchored.py and the frozen MODEL). Every constant names its source. Prints the tables of destination-ledger.md.

usage: python3 ledger.py > out/ledger.txt
"""
import itertools
import json
import pathlib

HERE = pathlib.Path(__file__).resolve().parent

# ---- destination (MODEL s0) -------------------------------------------------------------------------------------
WALL_NOW, WALL_DEST = 125.77, 83.88
CONV_SINGLE, CONV_COMPOSED = 0.385, 0.322
GAP_LO = (WALL_NOW - WALL_DEST) / CONV_SINGLE        # 108.8
GAP_HI = (WALL_NOW - WALL_DEST) / CONV_COMPOSED      # 130.1
C = 0.88                                             # MODEL s3.3 robust pairwise composition
BAR = 9.80

# ---- exact counts, all 233 x1 blocks (census/out/base-x1-all.tsv, MODEL s1, prior lz census) ---------------------
N_BYTES = 209_697_662        # Open output bytes before RLE1 (census n); output with RLE1 209.7 MB
R_RUNS = 15_141_602          # maximal L runs
M_VIS = 26_567_581           # Open retained rows (visits)
STRIPS = 755_021
STEPS = 2_668_970
BANDS_SEALED = 827_858
BANDS_MAX = 598_260
D2 = 1_831_217               # R4 model-M lower bound on right-end compositions
Z = 5_824_154                # greedy LZ77 phrases, all 233 (prior census; TRAIN reproduced exactly)
Z_ANCH_RATIO = 1.15431       # anchored.py, TRAIN pooled (3,367,101 / 2,916,970)
CELLS_FWD = 28.58e6          # SPI(',') forward constructor events x1 (W1)
FAULTS_X1 = 218_452 / 4      # MODEL s1 first-touch faults are x4
GHZ = 4.881

# ---- 0.5.38 stage table (MODEL s1), central [lo, hi] ------------------------------------------------------------
stage = {  # name: (lo, hi, lane?)
    "magic scan": (3.6, 3.6, False),
    "scan + Huffman": (37.9, 39.2, False),
    "front non-queue (MTF/RLE2 + Pass 1)": (28.0, 36.0, False),  # 40-44 minus queue 8-12
    "queue pushes (in the front)": (8.0, 12.0, True),
    "arena": (9.8, 9.8, True),
    "eliminate": (18.2, 24.6, True),
    "seal": (10.8, 10.8, True),
    "wiring": (20.42, 20.42, True),
    "edited_length + tape": (3.0, 5.0, True),
    "chase": (29.2, 29.2, True),
    "spelling per-event": (31.5, 31.5, True),
    "first touch": (70.2, 70.2, False),
    "CRC + RLE1 + stores": (19.94, 19.94, False),
    "fallback, other": (7.0, 7.0, False),
}
mid = lambda t: (t[0] + t[1]) / 2
POOL = sum(mid(v) for v in stage.values() if v[2])
POOL_LO = sum(v[0] for v in stage.values() if v[2])
POOL_HI = sum(v[1] for v in stage.values() if v[2])
NONLANE = sum(mid(v) for v in stage.values() if not v[2])
STAGE_SUM = POOL + NONLANE
OUTPUT_FIXED = 70.2 + 19.94                          # first touch + CRC/RLE1/stores (byte-proportional, not lane)


def p(*a):
    print(*a)


def hdr(s):
    p("\n== " + s)


hdr("A. destination arithmetic")
p(f"gap {GAP_LO:.1f} (single, 0.385) .. {GAP_HI:.1f} (composed, 0.322) ms x1; with c={C}: "
  f"{GAP_LO / C:.1f} .. {GAP_HI / C:.1f} priced saving")
p(f"lane pool {POOL:.2f} [{POOL_LO:.2f}, {POOL_HI:.2f}]; non-lane {NONLANE:.2f}; stage sum {STAGE_SUM:.2f} "
  f"(s1 states total ~300-306: the rows over-sum by {STAGE_SUM - 303:.1f})")
for basis, tot in (("total 303", 303.0), ("stage sum", STAGE_SUM)):
    p(f"  basis {basis}: T_dest = {tot - GAP_LO:.1f} (single) / {tot - GAP_HI:.1f} (composed); "
      f"minus fixed output path {OUTPUT_FIXED:.2f} -> {tot - GAP_LO - OUTPUT_FIXED:.1f} / "
      f"{tot - GAP_HI - OUTPUT_FIXED:.1f} for magic+Huffman+front+lane+other (today {tot - OUTPUT_FIXED:.1f})")

hdr("B. per-stage floors (x1 ms): today, floor, class")
SYMS_X1 = 99_915_472 / 4
MTFRUNS_X1 = 65_307_816 / 4
cyc = 1 / GHZ
floors = [
    # stage, today, floor value, class, basis
    ("magic scan", 3.6, 0.0, "modelled", "fusable DRAM-bound scan; paper ceiling 3.60 (prior)"),
    ("scan + Huffman", 38.55, SYMS_X1 * 3.49 * cyc / 1e6, "modelled",
     "hard chain 3.49 cyc/sym x 24.98 M syms (i9-floors; plausible 4.525 cyc -> 23.16)"),
    ("MTF/RLE2", None, MTFRUNS_X1 * 4.45 * cyc / 1e6, "modelled", "p5 RThroughput 4.45 cyc/run x 16.33 M runs"),
    ("Pass 1 thin path", None, MTFRUNS_X1 * 3.97 * cyc / 1e6, "modelled", "llvm-mca 3.97 cyc/run"),
    ("front non-queue (MTF+Pass1 after #3940)", 32.0, MTFRUNS_X1 * (4.45 + 3.97) * cyc / 1e6, "modelled",
     "sum of the two hard floors; plausible floors 22.48 + 17.39 = 39.87"),
    ("constructor, Open frame", 9.8 + 21.4 + 10.8, D2 * 5.327e-6 + STRIPS * 7.785e-6 + BANDS_MAX * 5.921e-6,
     "proved count x modelled price", "R4 d_2 x step floor 5.327 + strips x 7.785 + maximal bands x 5.921"),
    ("constructor, Open frame at MEASURED prices", 42.0, D2 * 6.8e-6 + STRIPS * 11.54e-6 + BANDS_MAX * 13.0e-6,
     "proved count x measured price", "d_2 x 6.8 + strips x 11.54 + maximal bands x 13.0"),
    ("constructor, any cell-processing frame", None, R_RUNS * 0.86e-6, "proved count (I2/N1) x measured price",
     "events >= r x cheapest measured per-run op (thin run in a vector pass 0.86)"),
    ("constructor, cell frame at measured random-event price", None, CELLS_FWD * 9.52e-6, "measured (W2 E1)",
     "1.838 r events x 9.52 ns (forest dfs) ; cell kernel 13.37 -> 382"),
    ("consumer, inline-only tours", 20.42 + 4 + 29.2 + 31.5, N_BYTES / 16 * 1.956e-6, "proved count x model price",
     "R1 A1 V >= n/16 = 13.11 M x 1.956 ns (removed-visit value, wiring kept)"),
    ("consumer, Open frame at modelled floors", 85.12, 5.72 + 3.0 + 24.78 + M_VIS * 0.83e-6, "modelled",
     "wiring 5.72 + tape 3 + chase 24.78 + spell 4.05 cyc/row"),
    ("consumer, copy decoders (K)", None, 42.0, "VM-measured (E2: may only reject)",
     "P11.2 K 42.0-47.3 incl. RLE1+CRC; minus today's 16.38 RLE1+CRC -> delta 25.6-30.9"),
    ("resume acquisition, copy decoders", None, Z * 1.643 * 1.33e-6, "proved count x model price",
     "R10 RS-mem >= 1.643 probes a phrase x 1.33 (L2 with MLP)"),
    ("first touch (fresh 4 KiB pages)", 70.2, 70.2, "measured (E3)", "218,452 faults x4 x 5,308 cycles"),
    ("CRC", 12.75, N_BYTES * 14 / 64 * cyc / 1e6, "modelled", "Skylake p5 settle-crc 14 cyc / 64 B"),
    ("RLE1 + stores", 7.19, 7.19, "measured", "byte-proportional"),
    ("output path vs sequential DRAM write", 70.2 + 31.5 + 19.94, 209.7e6 * 0.6196e-6, "measured (E3)",
     "209.7 MB x 0.6196 ns/B = 129.9 (MODEL s3.4)"),
]
for s, today, fl, cls, basis in floors:
    t = "-" if today is None else f"{today:.2f}"
    p(f"  {s:<52} today {t:>7}  floor {fl:>7.2f}  [{cls}] {basis}")

hdr("C. non-lane in-scope saving assumptions (x1 ms)")
NL = {
    "realistic (prior STOP realistic: FJ1 0.7, MTF 1.88, Huffman 0-2.9, magic/CRC/sched 0)": 4.0,
    "disjoint ceilings (front 7.8 at hard floors, Huffman 9.0, magic 3.6, CRC 4.9, scheduling 2.5)": 27.8,
    "hard floors (every non-lane non-output stage at its section-B modelled floor)":
        3.6 + (38.55 - SYMS_X1 * 3.49 * cyc / 1e6) + (32.0 - MTFRUNS_X1 * 8.42 * cyc / 1e6) + (12.75 - N_BYTES * 14 / 64 * cyc / 1e6),
    "generous (overlapping paper ceilings: Huffman 9.0 + magic 3.6 + MTF 8.53 + FJ1 11.1 + format 8.28 + sched 2.5 + CRC 4.9)": 47.91,
}
for k, v in NL.items():
    p(f"  {v:6.2f}  {k}")

hdr("D. lane residual budget R = pool - (need - nonlane) at four corners")
corners = {"A gap 108.8, c 1": GAP_LO, "B gap 108.8 / 0.88": GAP_LO / C, "C gap 130.1, c 1": GAP_HI,
           "D gap 130.1 / 0.88": GAP_HI / C}
budget = {}
p(f"  {'non-lane assumption':<20}" + "".join(f"{k:>22}" for k in corners))
for k, v in NL.items():
    row = []
    for cn, need in corners.items():
        R = POOL - (need - v)
        budget[(k.split(' ')[0], cn[0])] = R
        row.append(f"{R:8.1f} ({R / R_RUNS * 1e6:4.2f} ns/run)")
    p(f"  {k.split(' (')[0]:<20}" + "".join(f"{x:>22}" for x in row))
p(f"  today's lane per run: {POOL / R_RUNS * 1e6:.2f} ns; per visit {POOL / M_VIS * 1e6:.2f} ns")

hdr("E. lane frames: residual lane cost (construction + consumption, all lane stages), x1 ms")
K_LO, K_HI = 42.0, 47.3
RLECRC = 12.75 + 3.63
frames = {
    "Open today": (POOL_LO, POOL, POOL_HI),
    "Open frame, every lane stage at modelled floor (R4 d_2, maximal bands)":
        (8 + 5.88 + D2 * 5.327e-6 + BANDS_MAX * 5.921e-6 + 5.72 + 3 + 24.78 + M_VIS * 0.83e-6,) * 3,
    "Open constructor floor + R1 minimum visits at floor consumer price":
        (8 + 5.88 + D2 * 5.327e-6 + BANDS_MAX * 5.921e-6 + N_BYTES / 16 * (5.72 + 3 + 24.78 + M_VIS * 0.83e-6) / M_VIS,) * 3,
    "SPI(',') free constructor, checked consumer (W2 spi-consumer +52.62 [41.10, 74.14])":
        (POOL - 74.14, POOL - 52.62, POOL - 41.10),
    "SPI(',') free constructor, W1 consumer (+61.4)": (POOL - 61.4,) * 3,
    "SPI(',') forest zero-mispredict floor 85.7 all-in (W2), checked consumer": (POOL - 52.62 - 34.2 + 85.7,) * 3,
    "F2 greedy LZ77, free acquisition (K delta 25.6-30.9, queue removed)": (K_LO - RLECRC, (K_LO + K_HI) / 2 - RLECRC, K_HI - RLECRC),
    "F2 + R10 resume floor (z x 1.643 x 1.33)": tuple(x + Z * 1.643 * 1.33e-6 for x in (K_LO - RLECRC, (K_LO + K_HI) / 2 - RLECRC, K_HI - RLECRC)),
    "F2 anchored parse (1.154 z) + R10 resume + 1 L2 source probe, free length":
        tuple(Z_ANCH_RATIO * k - RLECRC + Z * Z_ANCH_RATIO * (1.643 * 1.33 + 1.33) * 1e-6 for k in (K_LO, (K_LO + K_HI) / 2, K_HI)),
    "F2 anchored + R10 + 2 L2 probes (bit-vector + time table), free length":
        tuple(Z_ANCH_RATIO * k - RLECRC + Z * Z_ANCH_RATIO * (1.643 * 1.33 + 2 * 1.33) * 1e-6 for k in (K_LO, (K_LO + K_HI) / 2, K_HI)),
    "F2 with measured BWT source discovery 276 ns/copy": ((K_LO - RLECRC) + Z * 276e-6,) * 3,
}
# MODEL s3 rule 4: spelling sits at the DRAM write price; removing every visit frees only the per-visit share
# (0.557 ns x m = 14.80) of the 31.5 per-event spelling, so a copy lane keeps the 16.70 byte-proportional remainder.
RULE4 = 31.5 - 0.557e-6 * M_VIS
for k in [k for k in frames if k.startswith("F2") and "276" not in k]:
    frames[k + " [rule-4 basis]"] = tuple(x + RULE4 for x in frames[k])
for k, (lo, c_, hi) in frames.items():
    fits = [f"{cn}{nl[0]}" for (nl, cn), R in sorted(budget.items()) if c_ <= R]
    p(f"  {c_:8.1f} [{lo:6.1f}, {hi:6.1f}]  {k}\n            fits corners (non-lane r/d/h/g x A-D): {' '.join(fits) or 'none'}")

p(f"  rule-4 remainder kept by a copy lane: {RULE4:.2f} ms x1")
hdr("E2. Open-like frames: visits allowed per corner, constructor at its R4 floor (19.18 + queue 8)")
cons = 8 + 5.88 + D2 * 5.327e-6 + BANDS_MAX * 5.921e-6
pv = (5.72 + 3 + 24.78 + M_VIS * 0.83e-6) / M_VIS
for (nl, cn), R in sorted(budget.items()):
    v = (R - cons) / pv
    p(f"  non-lane {nl:<10} corner {cn}: V <= {v / 1e6:6.2f} M = {v / M_VIS:5.3f} m (R1 inline floor n/16 = "
      f"{N_BYTES / 16 / M_VIS:.3f} m; per-visit floor price {pv * 1e6:.3f} ns)")

hdr("F. F2 acquisition budget per phrase (length + source + resume), ns, central K")
kd = (K_LO + K_HI) / 2 - RLECRC
for (nl, cn), R in sorted(budget.items()):
    a = R - kd
    a4 = a - RULE4
    p(f"  non-lane {nl:<10} corner {cn}: acquisition <= {a:7.1f} ms = {a / Z * 1e6:6.2f} ns/phrase greedy, "
      f"{(R - (Z_ANCH_RATIO * (K_LO + K_HI) / 2 - RLECRC)) / (Z * Z_ANCH_RATIO) * 1e6:6.2f} anchored | rule-4: "
      f"{a4:7.1f} ms = {a4 / Z * 1e6:6.2f} greedy, "
      f"{(R - RULE4 - (Z_ANCH_RATIO * (K_LO + K_HI) / 2 - RLECRC)) / (Z * Z_ANCH_RATIO) * 1e6:6.2f} anchored")
p(f"  floors: R10 resume {1.643 * 1.33:.2f}; + 1 L2 source probe {1.643 * 1.33 + 1.33:.2f}; "
  f"+ 2 probes {1.643 * 1.33 + 2.66:.2f}; measured BWT discovery 276")
p(f"  bar condition (F2 alone): acquisition <= {POOL - kd - BAR:.1f} ms = {(POOL - kd - BAR) / Z * 1e6:.1f} ns/phrase; "
  f"rule-4 {POOL - kd - BAR - RULE4:.1f} ms = {(POOL - kd - BAR - RULE4) / Z * 1e6:.1f} ns/phrase")

hdr("G. SPI composition target (W1 numbers, then W2 checked)")
for name, ceil in (("W1 free-constructor ceiling 61.4", 61.4), ("W2 checked 52.62", 52.62)):
    p(f"  {name}: bar -> constructor (cells+trie+dict) <= {ceil - BAR:.1f} ms = {(ceil - BAR) / CELLS_FWD * 1e9 / 1e3:.2f} ns/cell")
    for (nl, cn), R in sorted(budget.items()):
        s_need = POOL - R
        room = ceil - s_need
        p(f"     non-lane {nl:<10} corner {cn}: lane saving needed {s_need:6.1f} -> constructor <= {room:7.1f} ms "
          f"({room / CELLS_FWD * 1e6:6.2f} ns/cell)")
p("  W2 measured: cell kernel K-iii 13.37 ns/cell (615.8 ms), idealised floor 3.85 [2.51, 7.63];"
  " forest dfs 9.52 ns/event + merge 5.06 ns/run (355.0 ms), zero-mispredict floor 85.7 ms")

hdr("H. owner levers (not campaign scope) and combinations")
OWNER = {"none": 0.0, "page 16-64 KiB folios": 37.9, "SMT first-touch helpers": 47.75, "reused output": 70.2}
best_frames = {"F2 free": POOL - frames["F2 greedy LZ77, free acquisition (K delta 25.6-30.9, queue removed)"][1],
               "F2 anchored 1-probe": POOL - frames["F2 anchored parse (1.154 z) + R10 resume + 1 L2 source probe, free length"][1],
               "F2 free rule-4": POOL - frames["F2 greedy LZ77, free acquisition (K delta 25.6-30.9, queue removed) [rule-4 basis]"][1],
               "F2 R10 rule-4": POOL - frames["F2 + R10 resume floor (z x 1.643 x 1.33) [rule-4 basis]"][1],
               "SPI free (checked)": 52.62, "Open floors": POOL - frames["Open frame, every lane stage at modelled floor (R4 d_2, maximal bands)"][1],
               "measured lane bodies (W1+W2 best)": 5.72, "none": 0.0}
p(f"  {'lane':<24}{'non-lane':<12}{'owner':<24}  sum   x0.88  reaches")
rows = []
for (fn, fs), (nn, nv), (on, ov) in itertools.product(best_frames.items(), [(k.split(' ')[0], v) for k, v in NL.items()], OWNER.items()):
    s = fs + nv + ov
    reach = [cn[0] for cn, need in corners.items() if s >= need]
    rows.append((fn, nn, on, s, reach))
for fn, nn, on, s, reach in rows:
    if on in ("none", "reused output") or fn in ("F2 free", "none"):
        p(f"  {fn[:23]:<24}{nn:<12}{on:<24}{s:6.1f} {s * C:6.1f}  {''.join(reach) or '-'}")

hdr("I. traffic and the fault-traffic coupling (reported separately, UNKNOWN transfer)")
for B in (3.39, 2.88, 2.73, 2.545):
    rate = 10.0 * B
    for base in (25.45, 27.5):
        d = rate - base
        lo, hi = FAULTS_X1 * 65 * d / GHZ / 1e6, FAULTS_X1 * 158 * d / GHZ / 1e6
        p(f"  B {B:.3f} B/B -> {rate:5.2f} GB/s at the destination; vs today {base}: {d:+5.2f} GB/s -> "
          f"first-touch penalty {lo:+5.1f} .. {hi:+5.1f} ms x1")

json.dump({"pool": POOL, "nonlane": NONLANE, "budget": {f"{a}|{b}": v for (a, b), v in budget.items()},
           "frames": {k: v for k, v in frames.items()}}, open(HERE / "out" / "ledger.json", "w"), indent=1)
