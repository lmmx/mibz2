"""E0 per-block reproduction against depth-one-routing-acquisition, and D1-D3 decisions.

Usage: python3 -I analyse.py  (from this directory)
"""
import csv
import hashlib
from pathlib import Path

HERE = Path(__file__).resolve().parent
PRIOR = HERE.parent / "depth-one-routing-acquisition" / "data"


def rows(path):
    with open(path) as f:
        return list(csv.DictReader(f, delimiter="\t"))


mine = rows(HERE / "data" / "heldout_blocks.tsv")
prior = rows(PRIOR / "heldout_blocks.tsv")
ctx = rows(HERE / "data" / "heldout_contexts.tsv")
multi = rows(PRIOR / "multi_context_summary.tsv")
assert hashlib.sha256((PRIOR / "heldout_blocks.tsv").read_bytes()).hexdigest().startswith("a64fc595")
assert len(mine) == len(prior) == 116
pairs = [("n", "n"), ("r_L", "r_L"), ("sigma", "sigma"), ("w0", "w0"), ("c_len", "c_len"),
         ("w_len", "w_len"), ("W_runs", "r_D_w"), ("C_runs", "r_L_C"), ("C_sigma", "sigma_C"),
         ("sum_r_Lc", "sum_r_Lc"), ("sum_sigma_c", "sum_sigma_c"),
         ("n_trigrams_in_C", "n_trigrams_in_C")]
bad = 0
for m, p in zip(mine, prior):
    assert m["block"] == p["block"]
    for a, b in pairs:
        if int(m[a]) != int(p[b]):
            bad += 1
            print("E0 MISMATCH", m["block"], a, m[a], p[b])
print(f"E0 per-block: {116 * len(pairs)} values compared, {bad} mismatches")

n = sum(int(m["n"]) for m in mine)
l_to_c_sub = sum(int(p["L_to_C_sub"]) for p in prior)
k1_c2w = sum(int(p["C_to_W_lab_sub"]) for p in prior)
k1_fact = int(multi[0]["fact_lab_sub"])
assert l_to_c_sub + k1_c2w == k1_fact, (l_to_c_sub, k1_c2w, k1_fact)
print(f"L->C labelled sub = {l_to_c_sub} ({l_to_c_sub / n:.4f} n); identity L->C + C->W = fact_lab_sub(K=1) holds")

by_block = {}
for r in ctx:
    by_block.setdefault(r["block"], []).append(r)
c_t = {m["block"]: int(m["C_T"]) for m in mine}
c_d = {m["block"]: int(m["C_D"]) for m in mine}
print("K\tR_K\tR'_K\tD1\tD1'\tliteral/ctx/n\timported_lab_sub/ctx/n\tD3")
k_star = k_star_dec = None
d3_at = {}
for mrow in multi:
    k = int(mrow["K"])
    sel = [b for b, v in by_block.items() if len(v) >= k]
    assert len(sel) == int(mrow["blocks"]) == 116
    dep = sum(c_t[b] + 8 * k for b in sel)
    dep_dec = sum(c_t[b] + c_d[b] + 8 * k for b in sel)
    per = sum(int(r["T"]) for b in sel for r in by_block[b][:k])
    per_dec = sum(int(r["T"]) + int(r["D"]) for b in sel for r in by_block[b][:k])
    lit = sum(int(r["literal_steps"]) + int(r["literal_cmps"]) for b in sel for r in by_block[b][:k])
    imp = int(mrow["fact_lab_sub"]) - l_to_c_sub
    rk, rkd = dep / per, dep_dec / per_dec
    lit_c, imp_c = lit / k / n, imp / k / n
    d3 = min(lit_c, imp_c) <= 0.10
    d3_at[k] = d3
    if rk <= 0.75 and k_star is None:
        k_star = k
    if rkd <= 0.75 and k_star_dec is None:
        k_star_dec = k
    print(f"{k}\t{rk:.4f}\t{rkd:.4f}\t{'yes' if rk <= 0.75 else 'no'}\t{'yes' if rkd <= 0.75 else 'no'}"
          f"\t{lit_c:.4f}\t{imp_c:.4f}\t{'yes' if d3 else 'no'}")
print(f"K* (routing-only) = {k_star}; K'* (decode-capable) = {k_star_dec}")
verdict = "PASS" if k_star is not None and d3_at[k_star] else "STOP"
print(f"VERDICT = {verdict}")
