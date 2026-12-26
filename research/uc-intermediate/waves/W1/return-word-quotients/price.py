"""Reproduce every net in return-word-quotients.md from the TRAIN aggregates and frozen MODEL.md prices.
All money in x1 ms. X1 visits = 26.57 M (MODEL.md s1). Fractions are TRAIN (x1 ord < 117) counts from agg_q*.txt.
Usage: python3 price.py"""
X1 = 26.57e6
NS = X1 / 1e6           # x1 ms per ns per visit-row (26.57)
WALL = 0.385            # MODEL s0 single-change conversion
BAR = 9.80
# MODEL s2 primitives
HOP, SPELL, REMOVED_REAL = 1.10, 0.61, 2.17
L3, MISP, PUT_INLINE = 4.45, 3.65, 5.55


def show(name, sav, con, cons, note=""):
    net = [sav[k] - con[2 - k] - cons[2 - k] for k in range(3)]  # lo uses lo saving, hi cost
    print(f"{name}: saving {sav[1]:.2f} [{sav[0]:.2f}, {sav[2]:.2f}]  constructor {con[1]:.2f} [{con[0]:.2f}, {con[2]:.2f}]"
          f"  consumer {cons[1]:+.2f} [{cons[0]:+.2f}, {cons[2]:+.2f}]  NET {net[1]:+.2f} [{net[0]:+.2f}, {net[2]:+.2f}] x1 ms"
          f"  = {net[1]*WALL:+.2f} ms wall  {note}")
    return net


# ---- B3-nat: byte-ordered literal pair links fused into wiring (agg_q6.txt, nat) ----
rem = 0.2683; cand = 0.3722
per_visit = (HOP, HOP + SPELL, REMOVED_REAL)            # lo: spelling DRAM-bound at ten workers (MODEL s3 rule 4)
sav = [rem * X1 * p / 1e6 for p in per_visit]
# constructor, ns per m-row: [lo, central, hi]
order = (0.00, 0.010, 0.030)                            # bucket loop reversal + rle_meta order
cmpc = (0.003, 0.005, 0.010)                            # one vector compare against the bucket end
gath = tuple(cand * g for g in (0.39, 0.49, 0.64))      # masked gather edges[v], cls[c], pair code, blend (prior 0.097/0.1979 ns per lane, -20%/+30%)
miss = tuple(cand * 0.146 * L3 / k for k in (8, 4, 1))  # edges[v] lines leaving a 256 KiB L2 (prior replay 14.6%), MLP 8/4/1
pops = (0.002, 0.003, 0.005)                            # popcount of patched lanes (taken check, mass check)
alias = (0.005, 0.016, 0.030)                           # anchor alias: one compare per band (3,553 bands/block)
fill = (0.004, 0.010, 0.020)                            # per-block pair-slot region fill (4,096 x 17 B from a template)
parts = [order, cmpc, gath, miss, pops, alias, fill]
con_ns = [sum(p[k] for p in parts) for k in range(3)]
con = [c * NS for c in con_ns]
cons = (-0.5, 0.2, 1.0)   # central: per-quantum pair-code popcount in the chase (exact taken check); lo: tape -27% codes; hi: pair slots outside L1 (7.1 M codes x ~0.14 ns)
print(f"B3 constructor ns/m-row: lo {con_ns[0]:.3f} central {con_ns[1]:.3f} hi {con_ns[2]:.3f}  (gather {gath[1]:.3f}, L2 miss {miss[1]:.3f})")
n3 = show("B3-nat", sav, con, cons, f"[bar {BAR}]")
show("B3-nat with 1.3x bookkeeping on constructor (checked reading)", sav, [c * 1.3 for c in con], cons)
print(f"B3 free ceiling (constructor 0): {sav[1]:.2f} [{sav[0]:.2f}, {sav[2]:.2f}] x1 ms = {sav[1]/108.8:.1%}-{sav[1]/130.1:.1%} of the gap")
# scalar form (the direct route's wiring is the scalar wire_fwd_edges_aa): +12-16 uops per S64 literal row (0.817 m)
sc = [0.817 * u / 4 / 4.6 * NS for u in (12, 14, 16)]     # 4 uops/cycle, 4.6 GHz
sc = [sc[k] + miss[k] * NS + (order[k] + pops[k] + alias[k] + fill[k]) * NS for k in range(3)]
show("B3-nat scalar form", sav, sc, cons)
# A/B prior control (psi-closure-decay s6): cut 0.1979, increment 0.242 ns/row, at this file's per-visit prices
ab = [0.1979 * X1 * p / 1e6 for p in per_visit]
show("control A/B prior (re-priced)", ab, [0.242 * NS] * 3, cons, "(prior: 1.5 ms wall at its own prices)")

# ---- B1: tower-quotient walk (agg_q5.txt): coherent visits 421,064 / 13,042,101, runs 367,654 ----
coh = 421064 / 13042101; runs = 367654 / 13042101
sav1 = [coh * X1 * HOP / 1e6 * f for f in (0.3, 0.6, 1.0)]  # hop replaced by an add: at most the hop
lookup = [X1 * u / 1e6 for u in (0.20, 0.33, 0.45)]          # per-hop band state: +3-5 instr on a ~12-instr issue-bound hop
mis = [runs * X1 * MISP / 1e6 * f for f in (1, 2, 2)]        # enter/leave coherent runs
bandof = [X1 * b / 1e6 for b in (0.05, 0.10, 0.15)]          # band_of table, m x u16 written at construction
show("B1 tower-quotient walk", sav1, [bandof[k] + mis[k] for k in range(3)], lookup)

# ---- B2: band-edge doubling at construction, short16 (agg_q3.txt) ----
rem2 = 0.4522; e = 0.1039; inc = 0.1191
sav2 = [rem2 * X1 * p / 1e6 for p in per_visit]
mint = [e * X1 * c / 1e6 for c in (PUT_INLINE, 7.5, 10.0)]
win = [inc * X1 * c / 1e6 for c in (4.0, 5.8, 7.6)]
comp = [X1 * c / 1e6 for c in (0.15, 0.20, 0.25)]
haz = [X1 * c / 1e6 for c in (0.20, 0.30, 0.50)]
show("B2 band-edge doubling (short16)", sav2, [mint[k] + win[k] + comp[k] + haz[k] for k in range(3)], (0, 0, 0),
     "(+ code-space refusal on 13/117 TRAIN, 59/60 DEV blocks)")

# ---- B2f: fanout-1 pair links (agg_q3/q5): removed 0.0837, fan1 rows 0.0962, fan1 bands 145,033 TRAIN ----
sav2f = [0.0837 * X1 * p / 1e6 for p in per_visit]
bands_x1 = 145033 * X1 / 13042101
mintf = [bands_x1 * c / 1e6 for c in (PUT_INLINE, 7.5, 10.0)]
patchf = [0.0962 * X1 * c / 1e6 for c in (0.45, 0.60, 0.90)]
spill = [X1 * c / 1e6 for c in (0.0, 0.05, 0.10)]          # +21 KiB dictionary: inline16 leaves L1 for part of the codes
show("B2f fanout-1 pairs", sav2f, [mintf[k] + patchf[k] for k in range(3)], spill)

# ---- B3-nat on the distinct DEV regime (agg_q6_dev.txt): ns per m-row, priced separately (MODEL s3 rule 6) ----
for tag, r_, c_, mr in (("x1 TRAIN", 0.2683, 0.3722, 0.146), ("distinct DEV", 0.2392, 0.3479, 0.25)):
    s = [r_ * p for p in per_visit]
    c = [order[k] + cmpc[k] + c_ * (0.39, 0.49, 0.64)[k] + c_ * mr * L3 / (8, 4, 1)[k] + pops[k] + alias[k] + fill[k]
         for k in range(3)]
    print(f"B3-nat {tag}: saving {s[1]:.3f} ns/m-row, constructor {c[1]:.3f} [{c[0]:.3f}, {c[2]:.3f}], net {s[1]-c[1]:+.3f}"
          f" [{s[0]-c[2]:+.3f}, {s[2]-c[0]:+.3f}] ns per m-row")
