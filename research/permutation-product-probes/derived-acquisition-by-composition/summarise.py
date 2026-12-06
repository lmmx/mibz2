"""Summarise data/heldout_blocks.tsv against the frozen decision rules (registration.md)."""
import csv
import sys

rows = list(csv.DictReader(open(sys.argv[1]), delimiter="\t"))
S = lambda k: sum(int(r[k]) for r in rows)
n = S("n")
V4D = 11_996_922
print(f"blocks {len(rows)}  sum n {n:,}  sum r(L) {S('r_L'):,}")
for d in range(1, 9):
    print(f"  u_{d}: width {S(f'width{d}'):,} ({S(f'width{d}')/n:.4f} n)  r_D {S(f'r_D{d}'):,}  "
          f"chain bands {S(f'bands{d}'):,}  merged {S(f'merged{d}'):,}")
for m in ("sub", "hop"):
    print(f"\n=== metric E_{m} ===")
    chain = lambda D: sum(S(f"level{d}_{m}") for d in range(1, D + 1))
    for D in (4, 8):
        dr, ch = S(f"direct{D}_{m}"), chain(D)
        per = [sum(int(r[f"level{d}_{m}"]) for d in range(1, D + 1)) / int(r[f"direct{D}_{m}"]) for r in rows]
        print(f"D={D}: direct {dr:,} ({dr/n:.4f} n)  chain {ch:,} ({ch/n:.4f} n)  ratio {ch/dr:.4f}  "
              f"per-block [{min(per):.3f}, {max(per):.3f}]  blocks<0.90: {sum(p <= 0.90 for p in per)}")
        for j in range(1, D):
            v = S(f"via{j}_{D}_{m}")
            print(f"   via({j},{D}) {v:,}  ratio {v/dr:.4f}")
    db = S(f"doubling8_{m}")
    print(f"doubling(8) {db:,} ratio {db/S(f'direct8_{m}'):.4f}")
    print("direct by depth:", ", ".join(f"d{d} {S(f'direct{d}_{m}')/n:.4f}n" for d in range(1, 9)))
    lv = [S(f"level{d}_{m}") for d in range(1, 9)]
    print("levels:", ", ".join(f"{x:,}" for x in lv))
    print("level ratios l_d/l_(d-1):", ", ".join(f"{lv[i]/lv[i-1]:.3f}" if lv[i-1] else "n/a" for i in range(1, 8)))
    print(f"D2 geometric (all <= 0.5): {all(lv[i] <= 0.5 * lv[i-1] for i in range(1, 8))}; "
          f"first-level share {lv[0]/sum(lv):.4f}")
    t, td, tf = S(f"tree_{m}"), S(f"tree_direct_{m}"), S(f"tree_first_{m}")
    print(f"tree(16) {t:,} ({t/n:.3f} n)  direct_sum {td:,} ({td/n:.3f} n)  first_letter {tf:,}  "
          f"tree/direct {t/td:.4f}  tree/first {t/tf:.4f}  D3 (<=0.50): {t <= 0.5*td}")
    print(f"context: level1 {lv[0]/n:.4f} n; v4d direct trigram {V4D/n:.4f} n")
print(f"\ntree nodes {S('tree_nodes')}, targets {S('tree_targets')}")

# Diagnostic (post hoc, no verdict): steps per parent band.
print("\nsteps per parent chain band (E_sub):")
print(f"  L -> u_1: {S('level1_sub')/S('r_L'):.3f} per r(L) band")
for d in range(2, 9):
    lv, par = S(f"level{d}_sub"), S(f"bands{d-1}")
    nz = [r for r in rows if int(r[f"level{d}_sub"]) > 0]
    pn = sum(int(r[f"bands{d-1}"]) for r in nz)
    print(f"  u_{d-1} -> u_{d}: {lv/par:.3f} per parent band; over {len(nz)} blocks with a proper step: "
          f"{lv/pn if pn else 0:.3f}")
print(f"  direct L -> u_8: {S('direct8_sub')/S('r_L'):.3f} per r(L) band")
