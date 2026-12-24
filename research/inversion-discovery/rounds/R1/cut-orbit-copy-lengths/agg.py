"""Aggregate cutorbit.py JSONL outputs. Usage: python3 agg.py out_s12.jsonl [more.jsonl ...]"""
import json
import sys

import numpy as np

rows = []
for f in sys.argv[1:]:
    rows += [json.loads(l) for l in open(f)]
ids = [r["id"] for r in rows]
S = lambda k: sum(r[k] for r in rows)  # noqa: E731
n, m = S("n"), S("m")
print(f"blocks {len(rows)} ids {ids}")
print(f"n {n:,} m {m:,} m/n {m/n:.4f} r {S('r'):,} thin_runs {S('thin_runs'):,} sealed_bands {S('sealed_bands'):,} "
      f"maximal_bands {S('maximal_bands'):,} long_visits {S('visits_long'):,}")
cuts = S("cuts_P1")
print(f"cut points of pi_R in R-order (P_1) {cuts:,} = {cuts/m:.4f} m = {cuts/S('sealed_bands'):.1f} x sealed bands "
      f"= {cuts/S('thin_runs'):.4f} x thin runs")
tw = S("twin_pairs")
print(f"twin pairs {tw:,} ({tw/m:.4f} m); row-adjacent (same thin run) {S('twin_rowadjacent'):,} "
      f"({S('twin_rowadjacent')/tw:.4f})")
ns = S("strands")
print(f"strands {ns:,}; strand steps {S('strand_steps'):,}; mean lam {S('strand_steps')/ns:.3f} visits; "
      f"mean bytes (block-weighted by strands) {sum(r['strand_bytes_mean']*r['strands'] for r in rows)/ns:.1f}")
h = np.sum([r["strand_len_log2"] for r in rows], axis=0)
print("strand length log2 hist [1],[2-3],[4-7],...:", h.tolist())
print("\nbackward-orbit work W(D) (pair-steps) and resolved twin pairs, vs depth D:")
print(f"{'D':>6} {'W(D)':>10} {'W/m':>7} {'resolved':>10} {'res/twins':>9}")
for D in rows[0]["W_depth"]:
    W = sum(r["W_depth"][D] for r in rows)
    Rr = sum(r["resolved_twins_depth"][D] for r in rows)
    print(f"{D if int(D) < 1<<29 else 'inf':>6} {W:>10,} {W/m:>7.4f} {Rr:>10,} {Rr/tw:>9.4f}")
print(f"forward strand-walk steps sum(lam_s+1) {S('walk_steps_forward'):,} = {S('walk_steps_forward')/m:.4f} m")
print("\nideal consumer (copy from either R-neighbour visited earlier, pair lam <= D, per-row records):")
print(f"{'D':>6} {'copies':>9} {'saved':>9} {'saved/m':>8} {'bytes':>11} {'bytes/n':>8} {'B/copy':>7} "
      f"{'vis/copy':>8} {'long_saved':>10} {'long%':>6}")
LV = S("visits_long")
for D in rows[0]["ideal"]:
    c = sum(r["ideal"][D]["copies"] for r in rows)
    s = sum(r["ideal"][D]["saved"] for r in rows)
    by = sum(r["ideal"][D]["bytes"] for r in rows)
    ls = sum(r["ideal"][D]["long_saved"] for r in rows)
    print(f"{D if int(D) < 1<<29 else 'inf':>6} {c:>9,} {s:>9,} {s/m:>8.4f} {by:>11,} {by/n:>8.4f} {by/max(c,1):>7.1f} "
          f"{s/max(c,1):>8.2f} {ls:>10,} {ls/LV:>6.3f}")
c = S2 = None
st = [r["starts"] for r in rows]
c = sum(x["copies"] for x in st)
s = sum(x["saved"] for x in st)
by = sum(x["bytes"] for x in st)
ls = sum(x["long_saved"] for x in st)
rw = sum(x["rec_writes"] for x in st)
ev = sum(x["start_events"] for x in st)
print(f"\nstarts-only consumer (records at chased strand-orbit entries, full depth): copies {c:,} saved {s:,} "
      f"({s/m:.4f} m) bytes {by:,} ({by/n:.4f} n) B/copy {by/c:.1f} vis/copy {s/c:.2f} long_saved {ls:,} "
      f"({ls/LV:.3f}); record writes {rw:,}; start events {ev:,} ({ev/m:.4f} m)")
dh = np.sum([r["ideal"][list(r["ideal"])[-1]]["dist_log2"] for r in rows], axis=0)
print("ideal(inf) copy source distance log2 bytes hist:", dh.tolist())
tot = dh.sum()
for lim, name in ((15, "<32KiB"), (18, "<256KiB"), (20, "<1MiB")):
    print(f"  share {name}: {dh[:lim].sum()/tot:.3f}")
lh = np.sum([r["ideal"][list(r["ideal"])[-1]]["len_log2"] for r in rows], axis=0)
print("ideal(inf) copy length log2 visits hist:", lh.tolist())
