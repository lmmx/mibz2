"""Summarise data/heldout_blocks.tsv against the frozen rules in registration.md."""
import csv
import sys

rows = list(csv.DictReader(open(sys.argv[1]), delimiter="\t"))
S = lambda k: sum(int(r[k]) for r in rows)
n = S("n")
out = []
p = out.append
p(f"blocks {len(rows)}  sum n {n:,}  sum r(L) {S('r_L'):,}")
us = [int(r["U"]) for r in rows]
p(f"|U| mean {sum(us)/len(us):.2f} min {min(us)} max {max(us)}; |A_U| {S('A_U_rows'):,} ({S('A_U_rows')/n:.4f} n); "
  f"A_U intervals mean {S('A_U_ivs')/len(rows):.2f}; A_U bands {S('A_U_bands'):,} ({S('A_U_bands')/S('r_L'):.4f} r(L))")
s_u, f_u, h_u, au = S("S_U_sub"), S("F_U_sub"), S("H_U_sub"), S("root_AU_sub")
p("")
p("=== roots {I(c)}_{c in U}, E_sub ===")
p(f"S_U (separate)   {s_u:>13,}  {s_u/n:.4f} n")
p(f"  E(L -> A_U)    {au:>13,}  {au/n:.4f} n")
p(f"F_U (flat)       {f_u:>13,}  {f_u/n:.4f} n  F/S {f_u/s_u:.4f}")
p(f"H_U (halving)    {h_u:>13,}  {h_u/n:.4f} n  H/S {h_u/s_u:.4f}")
ratio = h_u / s_u
verdict = "PASS" if ratio <= 0.50 else ("IMPROVE" if ratio <= 0.90 else "FAIL")
per = sorted(int(r["H_U_sub"]) / int(r["S_U_sub"]) for r in rows)
p(f"U1 (H_U <= 0.50 S_U): ratio {ratio:.4f} -> {verdict}; per-block H/S [{per[0]:.3f}, {per[-1]:.3f}], median {per[len(per)//2]:.3f}")
lv = [S(f"H_level{k}_sub") for k in range(8)]
p("H_U step mass by level (0 = L -> A_U): " + ", ".join(f"{x:,}" for x in lv))
p("S_U E_hop (reference) " + f"{S('S_U_hop'):,} ({S('S_U_hop')/n:.4f} n); union arms: E_hop not defined in the copied engine for multi-interval targets")
p("")
p("=== 16 widest 4-gram targets, E_sub totals ===")
for name, root, sec in [("S_U", s_u, S("sec_S_sub")), ("F_U", f_u, S("sec_F_sub")), ("H_U", h_u, S("sec_H_sub"))]:
    p(f"{name}: roots {root:,} + second stage {sec:,} = {root+sec:,} ({(root+sec)/n:.4f} n)")
tot = h_u + S("sec_H_sub")
p(f"U2 (total_16(H_U) <= 1.00 n): {tot/n:.4f} n -> {'PASS' if tot <= n else 'FAIL'}")
p(f"against tree(16) 191,078,504 (1.830 n): {tot/191078504:.4f}; first_letter(16) 191,734,439 (1.837 n): {tot/191734439:.4f}")
p(f"E_hop first_letter(16) reproduced: {S('S_U_hop') + S('sec_S_hop'):,}")
print("\n".join(out))
