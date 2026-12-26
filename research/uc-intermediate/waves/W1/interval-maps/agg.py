"""Aggregate out/ivm-x1-train.jsonl (117 TRAIN blocks) into pooled totals and ratios. usage: python3 agg.py FILE"""
import json
import sys

L = [json.loads(l) for l in open(sys.argv[1])]
nb = len(L)
A = {k: sum(d["anat"][k] for d in L) for k in L[0]["anat"]}
print(f"blocks {nb}  n {sum(d['n'] for d in L):,}")
print("== interval anatomy of Open's R (pooled) ==")
for k, v in A.items():
    print(f"  {k:14s} {v:>12,}  per block {v / nb:>10,.1f}")
law_ok = sum(d["anat"]["lit_law"] == d["anat"]["lit_bands"] for d in L)
print(f"  literal-band law (lit_law == maximal literal bands): {law_ok}/{nb} blocks exact")
m = sum(d["open"]["V"] for d in L)
r = A["r"]
thin = A["thin_runs"]
print(f"  m {m:,}  r {r:,}  thin runs {thin:,}  strips {A['strips']:,}")
print(f"  kR/strips {A['kR'] / A['strips']:.3f}  kLF/strips {A['kLF'] / A['strips']:.3f}  "
      f"lit/m {A['lit'] / m:.4f}  thin_regions/m {A['thin_regions'] / m:.4f}")
fams = [k for k in L[0] if isinstance(L[0][k], dict) and "V" in L[0][k]]
keys = ["V", "p_self", "p_G", "p_Q", "D", "Lam", "long", "long_bytes", "lit", "N_frag", "cells", "sep_cells", "chains",
        "N_frag_R@R", "R_cells@R", "R_children@R", "N_frag_R", "R_cells", "R_children"]
print("== families (pooled over TRAIN; ratios to Open's m / r / thin runs) ==")
hdr = f"{'family':14s} {'V/m':>7s} {'p_self/m':>9s} {'p_self/blk':>10s} {'p_G/blk':>8s} {'p_Q/blk':>8s} {'D/blk':>7s} " \
      f"{'Lam KB/blk':>10s} {'long/V':>7s} {'Nfrag/r':>8s} {'cells/r':>8s} {'chain%':>7s} {'NfragR/thin':>11s}"
print(hdr)
tot = {}
for f in fams:
    S = {k: sum(d[f].get(k, 0) for d in L) for k in keys}
    tot[f] = S
    nfr = S["N_frag_R@R"] or S["N_frag_R"]
    print(f"{f:14s} {S['V'] / m:7.4f} {S['p_self'] / m:9.4f} {S['p_self'] / nb:10.1f} {S['p_G'] / nb:8.1f} "
          f"{S['p_Q'] / nb:8.1f} {S['D'] / nb:7.1f} {S['Lam'] / nb / 1024:10.1f} {S['long'] / S['V']:7.3f} "
          f"{(S['N_frag'] / r) if S['N_frag'] else float('nan'):8.3f} {(S['cells'] / r) if S['cells'] else float('nan'):8.3f} "
          f"{(100 * S['chains'] / S['N_frag']) if S['N_frag'] else float('nan'):7.1f} {(nfr / thin) if nfr else float('nan'):11.3f}")
json.dump(dict(blocks=nb, anat=A, m=m, families=tot), open(sys.argv[1].replace(".jsonl", ".agg.json"), "w"), indent=1)
