#!/usr/bin/env python3
"""Aggregate tor-census JSON lines (E0 counts) and price the resume-offset recurrence test.

Usage: python3 agg.py out/train.jsonl
Scale to x1 (233 Open blocks): by m (census/out/base-x1-all.tsv sum of m) for visit-proportional terms,
by z for phrase-proportional terms (z_x1 = 5,824,154, P11.2) -- both reported.
"""
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
rows = [json.loads(l) for l in open(sys.argv[1])]
base = (HERE / "../../../census/out/base-x1-all.tsv").read_text().splitlines()
hd = base[0].split("\t")
M_X1 = sum(int(dict(zip(hd, r.split("\t")))["m"]) for r in base[1:])
N_X1 = sum(int(dict(zip(hd, r.split("\t")))["n"]) for r in base[1:])
Z_X1 = 5_824_154
GEO = ["L64-aligned", "run16-aligned", "rows-radius64", "runs-radius16", "runs-radius32", "run32-aligned"]
CLS = ["1", "2-3", "4-7", "8-15", "16-31", "32-63", "64-127", "128-255", ">=256", "all"]


def tot(key):
    return sum(r[key] for r in rows)


def sumagg(kind):
    out = []
    for c in range(len(CLS)):
        a = {}
        for r in rows:
            for k, v in r[kind][c].items():
                if isinstance(v, list):
                    a[k] = [x + y for x, y in zip(a.get(k, [0] * len(v)), v)]
                else:
                    a[k] = a.get(k, 0) + v
        out.append(a)
    return out


n, m, z, lits = tot("n"), tot("m"), tot("z"), tot("lits")
ver = [sum(r["verify"][i] for r in rows) for i in range(3)]
sm, sn, sz = M_X1 / m, N_X1 / n, Z_X1 / z
print(f"blocks {len(rows)}  n {n:,}  m {m:,}  z {z:,} (literals {lits:,})  n/z {n / z:.2f}  m/z {m / z:.3f}")
print(f"x1 totals: m {M_X1:,}  n {N_X1:,}  z {Z_X1:,};  scale by m {sm:.4f}, by n {sn:.4f}, by z {sz:.4f}")
print(f"z scaled by n to x1: {z * sn:,.0f} (P11.2 measured {Z_X1:,})")
print(f"recurrence verified: {ver[0]:,} steps by psi-bucket rank (all steps), {ver[1]:,} also by direct L count "
      f"(window <= 1024 rows), {ver[2]:,} larger windows (rank check only); 0 failures (asserts)")

for kind, title in (("byte", "byte-level greedy LZ77 parse (nearest-in-rank source)"),
                    ("visit", "visit-aligned parse in Open's frame (copy ends at the last target visit <= t + LPF)")):
    A = sumagg(kind)
    print(f"\n== {title} ==")
    print("class | copies | bytes | steps | breaks/copy | nobreak | " + " | ".join(f"OOL {g}/copy" for g in GEO))
    for c, a in zip(CLS, A):
        if not a["copies"]:
            continue
        cp = a["copies"]
        print(f"{c} | {cp:,} | {a['bytes']:,} | {a['steps']:,} | {a['breaks'] / cp:.2f} | {a['nobreak'] / cp:.4f} | "
              + " | ".join(f"{x / cp:.2f}" for x in a["ool"]))
    a = A[-1]
    print(f"all: steps/copy {a['steps'] / a['copies']:.2f}; breaks/step {a['breaks'] / a['steps']:.4f}; "
          f"steps after the first break / steps {a['fbfe'] / a['steps']:.3f}; |d0|<=15 {a['d0_le15'] / a['copies']:.3f}; "
          f"|d0|=1 {a['d0_1'] / a['copies']:.3f}")
    print("walk-the-tail steps/copy (from first OOL step): " + ", ".join(f"{g} {x / a['copies']:.2f}" for g, x in zip(GEO, a["tail"])))

V = sumagg("visit")[-1]
print("\n== Open-frame (visit-aligned) resume facts ==")
vc = V["copies"]
print(f"visit copies {vc:,}; visits inside {tot('vskip'):,} = {tot('vskip') / m:.4f} m")
print(f"resume step break-free (b_l' = a_l' + d0): {tot('res_breakfree'):,} = {tot('res_breakfree') / vc:.5f}")
print(f"source start row retained (a source visit): {tot('src_start_ret') / vc:.4f}")
print("resume step out of the source's line: " + ", ".join(
    f"{g} {sum(r['vool_res'][i] for r in rows) / vc:.4f}" for i, g in enumerate(GEO)))
print(f"constant-offset prefix copies: {tot('vcopies_cf'):,} covering {tot('vskip_cf'):,} visits = {tot('vskip_cf') / m:.4f} m "
      f"(|d0| <= 15: {tot('vskip_cf15') / m:.4f} m)")
vh = [sum(r["vhist"][i] for r in rows) for i in range(8)]
print("visits per visit copy 1,2-3,4-7,8-15,16-31,32-63,64-127,128+: " + " ".join(f"{x / vc:.3f}" for x in vh))

# ---- price the decisive test (MODEL.md s2 prices; the premise's own formula) ----
print("\n== Decisive test, priced (x1 ms; premise formula: log a visit + OOL reads + one resume hop a phrase) ==")
P_HOP = (0.98, 1.10)
P_LOG = (0.068, 0.068)  # 4 B sequential store at the store floor 0.017 ns/B (R9 row log); traffic not charged here
B = sumagg("byte")[-1]
for kind, Agg_ in (("byte", B), ("visit", V)):
    cps = Agg_["copies"]
    for i, g in enumerate(GEO):
        lo = (M_X1 * P_LOG[0] + Agg_["ool"][i] * sn * P_HOP[0] + cps * sn * P_HOP[0]) / 1e6
        hi = (M_X1 * P_LOG[1] + Agg_["ool"][i] * sn * P_HOP[1] + cps * sn * P_HOP[1]) / 1e6
        print(f"{kind:5s} {g:14s}: OOL {Agg_['ool'][i] * sn / 1e6:6.2f} M x1, copies {cps * sn / 1e6:.2f} M -> "
              f"{lo:6.2f} - {hi:6.2f} ms x1")
print("thresholds (pic-DECISION s6): > 12.2-14.1 closes the corner's visit leg; < 27.2 earns a kernel replay")
print(f"literal in-line steps omitted by the formula: byte {(B['steps'] - min(B['ool'])) * sn / 1e6:.1f} M x1 steps "
      f"(each needs the source row a_k+1 and a window count)")

# ---- constant-offset co-travel oracles (Open frame) ----
NAMES = ["free (nearest-in-rank, both sides)", "source start a visit, |dr|<=15", "+source start walked",
         "+same aligned 16-rank line", "+walked+line16", "+same aligned 8-rank line", "+walked+line8"]
print("\n== constant-offset co-travel greedy oracles (Open frame; theta = min visits a copy 1/2/4/8) ==")
print(f"literal (1-byte word) visits / m: {tot('m') and sum(r['cf']['lit_visits'] for r in rows) / m:.4f}")
for v, nm in enumerate(NAMES):
    sk = [sum(r["cf"]["skip"][v][t] for r in rows) for t in range(4)]
    cp = [sum(r["cf"]["copies"][v][t] for r in rows) for t in range(4)]
    by = [sum(r["cf"]["bytes"][v][t] for r in rows) for t in range(4)]
    print(f"{nm:38s} skip/m " + " ".join(f"{x / m:.4f}" for x in sk) + " | copies x1 (M) "
          + " ".join(f"{x * sm / 1e6:.3f}" for x in cp) + " | visits/copy " + " ".join(f"{a / b:.1f}" for a, b in zip(sk, cp))
          + " | B/copy " + " ".join(f"{a / b:.0f}" for a, b in zip(by, cp)))
