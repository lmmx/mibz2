"""R6 a-ind-census: end-to-end pricing arithmetic (x1). Counts from census_all.jsonl / tfx_all.jsonl (233 blocks)."""
import json
cen = [json.loads(l) for l in open('census_all.jsonl')]
best = [json.loads(l) for l in open('tfx_all.jsonl')]
r = sum(x['r'] for x in cen); n = sum(x['n'] for x in cen)
N2 = sum(x['N2'] for x in cen); N2T = sum(x['N2T'] for x in cen); HuA = sum(x['HuA'] for x in cen)
tails = sum(x['tails_not_heads'] for x in cen); maxblk = sum(x['maxblk'] for x in cen)
S = sum(x['steps'] for x in best)
R = r + tails                      # |H u Tails| (+ p, negligible)
print(f"x1: n {n:,} r {r:,} |H u A| {HuA:,} ({HuA/r:.4f} r)  N2 {N2:,} ({N2/r:.4f} r)  N2T {N2T:,} ({N2T/r:.4f} r)")
print(f"    best found (tfx_d, target H) {S:,} steps ({S/r:.4f} r)  |H u Tails| {R:,} ({R/r:.4f} r)  sum maxblk {maxblk:,}")
print(f"    interval-order bound r - sum(maxblk) = {r-maxblk:,} ({(r-maxblk)/r:.4f} r)")
EL1, EL10 = 4.91, 5.33        # elim kernel floor 1T/10T, map/prices.md s4 (i9f:162)
L2_1, L2_10 = 1.15, 1.33      # rand_hop_mlp_open_l2 1T/10T (i9p:4961)
L3_1, L3_10 = 4.05, 4.45      # rand_hop_mlp_open_l3 1T/10T (i9p:4968)
ms = lambda cnt, ns: cnt * ns * 1e-6
budgets = {'pf': 57.67 - 21.39, 'cap': 85.07 - 11.70 - 21.39, 'direct': 82.87 - 21.39}
print("budgets for the acquisition (route-I rest 21.39 removed):", {k: round(v, 2) for k, v in budgets.items()})
print("rankers' step thresholds at 4.91:", {k: round(v / (r * EL1 * 1e-6), 3) for k, v in budgets.items()})
pos_l2 = ms(R, L2_1); pos_l2_10 = ms(R, L2_10); pos_l3 = ms(R, L3_10)
print(f"positions at H u Tails (>= 1 value-dependent gather each): L2 MLP 1T {pos_l2:.2f} / 10T {pos_l2_10:.2f}; L3 10T {pos_l3:.2f} ms")
rows = [('interval order bound r - sum maxblk', r - maxblk), ('right end x1 (ledger 1.812 r)', round(1.812 * r)),
        ('Zorich batches (8-block 1.1696 r)', round(1.1696 * r)), ('full induction floor |H u A|-1', HuA - 1),
        ('best found head-aware (tfx_d)', S), ('lower bound N2 (target H)', N2), ('lower bound N2T (target H u Tails)', N2T)]
for ctrl, lab in ((0.0, 'zero control (floor allowance)'), (3 * L2_1, '+3 L2-MLP probes/step control')):
    print(f"--- steps x ({EL1} + {ctrl:.2f}) ns + positions {pos_l2:.2f} (L2 MLP 1T allowance): {lab}")
    for name, cnt in rows:
        tot = ms(cnt, EL1 + ctrl) + pos_l2
        marg = {k: round(v - tot, 2) for k, v in budgets.items()}
        print(f"  {name:38s} {cnt:>12,} ({cnt/r:.4f} r)  steps {ms(cnt, EL1 + ctrl):7.2f}  total {tot:7.2f}  margins {marg}")
print("--- required all-in ns/step = (budget - positions@L2 1T) / steps")
for name, cnt in rows[4:]:
    print(f"  {name:38s}", {k: round((v - pos_l2) / (cnt * 1e-6), 2) for k, v in budgets.items()})
print("--- required step count at the 4.91 floor, zero control:", {k: f"{(v - pos_l2) / (EL1 * 1e-6):,.0f} = {(v - pos_l2) / (EL1 * 1e-6) / r:.4f} r = {(v - pos_l2) / (EL1 * 1e-6) / N2T:.3f} N2T" for k, v in budgets.items()})
