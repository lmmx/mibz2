"""Re-price the candidate's B2 select line with realisable hint loads (own census, agg.out).
Prices: lane-step 2.07-2.16 (P11.1 addendum), CA 0.05-0.10 (candidate, R4 A-uop), miss surcharge 3.12 =
rand_hop_mlp_open_l3 4.45 - _l2 1.33 (map/prices.md i9p:4968/4961), run-weighted miss 0.1685 / 0.307 (candidate).
Other ledger rows taken from the candidate's price.out unchanged (not re-derived)."""
NSEL = 15_141_602 - 233; A10 = 72.01; Z = 5.907e6
other = {'floor': 13.02 + 0 + 2.75 + 0.07 + 1.26 + 0, 'central': 17.50 + 0.78 + 8.45 + 0.81 + 3.77 + 0.51,
         'pess': 26.34 + 2.65 + 14.14 + 1.62 + 6.35 + 1.02}
ext = {'floor': 0.0, 'central': 0.097, 'pess': 0.362}
LS = {'floor': 2.07, 'central': 2.115, 'pess': 2.16}; CA = {'floor': 0.05, 'central': 0.075, 'pess': 0.10}
MS = {'floor': 0.1685, 'central': 0.1685, 'pess': 0.307}; EF = {'floor': 1.0, 'central': 0.9113, 'pess': 0.9113}
cases = {
  'candidate (nearest decoded row, unrealisable hint)': {'floor': 1.156, 'central': 1.363, 'pess': 1.570},
  'actual-source hint + 27 KiB dir64, directory load FREE (CA)': {'floor': 1.308, 'central': 1.308, 'pess': 1.308},
  'actual-source hint + dir64, directory load = 1 lane-step': {'floor': 1.749, 'central': 1.749, 'pess': 1.749},
  'actual-source hint + 3.4 KiB dir512 (candidate tier-2)': {'floor': 2.622, 'central': 2.622, 'pess': 2.622},
  'actual-source hint only (candidate mechanism as stated)': {'floor': 5.278, 'central': 5.278, 'pess': 5.278},
}
for nm, L in cases.items():
    print('##', nm)
    for k in ('floor', 'central', 'pess'):
        ex = L[k] * LS[k] + CA[k]
        ns = (ex + MS[k] * 3.12) / EF[k]
        b2 = NSEL * ns / 1e6; cr = ext[k] * 15_141_602 * ns / 1e6
        tot = b2 + cr + other[k]
        print(f"  {k}: loads {L[k]:.3f} select excl misses {ex:.3f} ns (kill 2.5) all-in {ns:.3f}; B2 {b2:.2f} + cross {cr:.2f}"
              f" + other {other[k]:.2f} = {tot:.2f} ms; residual {A10-tot:+.2f} ms = {(A10-tot)*1e6/Z:+.2f} ns/phrase")
