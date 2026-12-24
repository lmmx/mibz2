"""Aggregate counts8.jsonl (count.py) into the tables of resume-acquisition-bound.md and price them.
Prices (map/prices.md s4, 10T): rand_hop_mlp_open_l1 0.67 (i9p:4954), rand_hop_mlp_open_l2 1.33 (i9p:4961),
rand_hop_mlp_open_l3 4.45 (i9p:4968); R5 N1 MLP mix 1.86 (R7 RANKING N1); P11.1 kt16 gather-free interval step
2.07-2.16 VM-ns (reject-only, used as a realised select). Allowance (R7 RANKING s"F2 status"; K from principal P11.2): z_A = 6.0M resumes,
A_10 = 119.16 - K, minus D0 (floor 1.90 / realised 7.77) and h >= 0.33 ns/phrase.
usage: python3 agg.py counts8.jsonl > agg.out
"""
import json
import sys

import numpy as np

rows = [json.loads(l) for l in open(sys.argv[1])]
LBN = ["1", "2-3", "4-7", "8-15", "16-31", "32-63", "64-127", ">=128"]
keys = list(rows[0]["agg"].keys())
A = {k: np.sum([np.array(r["agg"][k]) for r in rows], axis=0) for k in keys}
n = sum(r["n"] for r in rows); rr = sum(r["r"] for r in rows); z = sum(r["z"] for r in rows)
cp = A["copies"]
print(f"blocks {[r['id'] for r in rows]}  n {n:,}  r {rr:,}  z {z:,}  copies-with-resume {int(cp.sum()):,}  "
      f"n/z {n/z:.2f}  z/r {z/rr:.4f}")
print("\nper length bucket (means per copy with a resume)")
hdr = ["l", "copies", "bytes/copy", "bsA", "bsA_max", "bsA_stable", "bs0_share", "walk_runs", "crossings",
       "anc_inside", "anc_tail", "anc_tail_runs", "anc_adj", "adj_start", "same_run_end", "gap_rule", "one_select",
       "far4096", "lam<l"]
print(" | ".join(hdr))
def line(name, sl):
    c = cp[sl].sum()
    f = lambda k: A[k][sl].sum() / c
    vals = [name, f"{int(c):,}", f"{A['bytes'][sl].sum()/c:.1f}", f"{f('bsA'):.3f}", f"{f('bsA_max'):.3f}",
            f"{f('bsA_stable'):.3f}", f"{f('any0'):.3f}", f"{f('walk_runs'):.2f}", f"{f('crossings'):.2f}",
            f"{f('anc_inside'):.3f}", f"{f('anc_tail'):.2f}", f"{f('anc_tail_runs'):.2f}", f"{f('anc_adj'):.3f}",
            f"{f('adj_start'):.3f}", f"{f('same_run_end'):.4f}", f"{f('gap_rule'):.4f}", f"{f('one_select_rule'):.4f}",
            f"{f('far4096'):.3f}", f"{f('lam_lt_l'):.3f}"]
    print(" | ".join(vals))
for i, nm in enumerate(LBN):
    line(nm, slice(i, i + 1))
line("l>=2", slice(1, None))
line("all", slice(0, None))
H = np.sum([np.array(r["hist_bsA_max"]) for r in rows], axis=0)
Hs = np.sum([np.array(r["hist_bsA_stable"]) for r in rows], axis=0)
Hr = np.sum([np.array(r["hist_rem"]) for r in rows], axis=0)
print("\nbsA_max histogram 0..10,11+:", H.tolist(), " shares:", np.round(H / H.sum(), 4).tolist())
print("bsA_stable histogram       :", Hs.tolist(), " shares:", np.round(Hs / Hs.sum(), 4).tolist())
print("fooling depth l-d histogram (0,1,2-3,4-7,8-15,16-63,64+):", Hr.tolist(), np.round(Hr / Hr.sum(), 4).tolist())
print("full phrase kept (LPF(t) = l) on sample:", sum(r["phrase_kept"] for r in rows), "/", sum(r["repair_sample"] for r in rows))
print("repair exists on sample:", sum(r["repair_exists"] for r in rows), "/", sum(r["repair_sample"] for r in rows),
      " min candidates per block:", [r["repair_cands_min"] for r in rows],
      " median:", [r["repair_cands_median"] for r in rows])
print("\npsi^k / LF^k piece counts P_k (runs of the preceding-k-mer column)")
for k in ["1", "2", "4", "8", "16", "32", "64"]:
    pk = sum(r["Pk"][k] for r in rows)
    per = [round(r["Pk_over_n"][k], 4) for r in rows]
    print(f"k={k:>2}: P_k/n {pk/n:.4f} (blocks {min(per)}-{max(per)})  P_k/r {pk/rr:.3f}")
sum_dbl = sum(sum(r["Pk"][k] for r in rows) for k in ["1", "2", "4", "8", "16", "32"]) / n
print(f"doubling tables k=1..32: sum P_k / n = {sum_dbl:.4f}")

# pricing
print("\npricing (ns per resume; corpus z_A = 6.0M resumes)")
zA = 6.0e6
allow = {}
for K in (58.6, 47.3, 47.15, 42.0, 34.09, 29.71):  # P11.2 measured transfer 42.0-47.3 (Open ratio 58.6); R7 K_class
    for D0 in (1.90, 7.77):
        a = (119.16 - K - D0 - 0.33 * zA / 1e6) / (zA / 1e6)
        allow[(K, D0)] = a
        print(f"  allowance K {K} D0 {D0}: {a:.2f} ns/resume")
c_all = cp.sum()
bs_mean = A["bsA_max"].sum() / c_all
bs_st = A["bsA_stable"].sum() / c_all
walk = A["walk_runs"].sum() / c_all
tail = A["anc_tail_runs"].sum() / c_all
for nm, pr in (("L1 MLP 0.67 (table > 32 KiB: inconsistent)", 0.67), ("L2 MLP 1.33", 1.33), ("MLP mix 1.86", 1.86),
               ("kt16 2.07", 2.07), ("kt16 2.16", 2.16), ("L3 MLP 4.45", 4.45)):
    print(f"  {nm:44s}: LB bsA_max {bs_mean*pr:6.2f} ns ({bs_mean*pr*zA/1e6:6.2f} ms) | LB stable {bs_st*pr:5.2f} | "
          f"anchor+tail >= {(1+tail)*pr:6.2f} ns ({(1+tail)*pr*zA/1e6:6.1f} ms) | walk {walk*pr:6.2f} ns "
          f"({walk*pr*zA/1e6:6.1f} ms) | break-even probes {allow[(58.6,7.77)]/pr:5.2f} (K 58.6, D0 7.77) / "
          f"{allow[(47.3,7.77)]/pr:5.2f} (K 47.3, D0 7.77) / {allow[(42.0,1.90)]/pr:5.2f} (K 42.0, D0 1.90)")
print(f"\nmeans per resume: bsA_max {bs_mean:.3f}  bsA_stable {bs_st:.3f}  anchor tail runs {tail:.2f}  walk {walk:.2f}")
# table route: doubling tables, query = popcount(l) lookups at L3 (tables exceed 256 KiB per block)
pc = 0.0
for i, nm in enumerate(LBN):
    pass
print("table route: per-block P_k tables at 8 B/piece:",
      {k: round(sum(r['Pk'][k] for r in rows) / len(rows) * 8 / 1024) for k in ["1", "4", "16", "32"]}, "KiB")
tot = sum(r["copies_resume"] for r in rows)
print("\nlocal-rule fooling: copies with a fooling column whose touched runs lie > rho runs from every run of x_s, x_t, x_{s+l}")
for rho in ["0", "16", "256", "4096"]:
    v = sum(r["far_fool"][rho] for r in rows)
    print(f"  rho {rho:>4}: {v:,} / {tot:,} = {v/tot:.4f}")
print("\nallowance after a class-H certificate (R7 RANKING N4: non-orbit-local constructors pay >= 6.81 ms) and break-even")
for K, D0 in ((58.6, 7.77), (47.3, 7.77), (42.0, 1.90)):
    a = (119.16 - K - 6.81 - D0 - 0.33 * zA / 1e6) / (zA / 1e6)
    print(f"  K {K} D0 {D0}: {a:.2f} ns/resume; break-even probes L2 1.33 {a/1.33:.2f}, kt16 2.07-2.16 "
          f"{a/2.16:.2f}-{a/2.07:.2f}, L3 4.45 {a/4.45:.2f}; LB bsA_max x price: L2 {bs_mean*1.33:.2f}, "
          f"kt16 {bs_mean*2.07:.2f}-{bs_mean*2.16:.2f}, L3 {bs_mean*4.45:.2f}")
