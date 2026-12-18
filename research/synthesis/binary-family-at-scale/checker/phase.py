"""Supplementary arm, added after the frozen protocol on the run's steer from the 18:25Z entry: winner-phase rounds
(docs/journal/2026-12-08-routing-and-spelling/phase_rounds.py, imported unmodified; deterministic, so one run per k)
on L_k with itinerary and height bands. The Part B decision rule is applied unchanged.
  python3 -I checker/phase.py > data/phase.tsv"""
import contextlib, io, math, os, statistics, sys
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.normpath(os.path.join(HERE, "../../../../docs/journal/2026-12-08-routing-and-spelling")))
with contextlib.redirect_stdout(io.StringIO()):
    import observable_recompression_check as oc, phase_rounds as ph
    from binary_family_check import Lk
K = [2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64, 96, 128, 160, 200]
def fit(xs, ys):
    mx, my = statistics.fmean(xs), statistics.fmean(ys)
    b = sum((x-mx)*(y-my) for x, y in zip(xs, ys)) / sum((x-mx)**2 for x in xs); return my - b*mx, b
print("mode\tk\tn\tr2-1\tR\tfallback\tmaxd/d0\tsumd/d0\tprods\tprods/(r2-1)")
res = {}
for mode in ("itin", "height"):
    for k in K:
        perm, lab = oc.bwt_input(Lk(k)); o = ph.run(perm, lab, mode); D = o["D"]; res[(mode, k)] = o["R"]
        print(f"{mode}\t{k}\t{len(perm)}\t{3*k+1}\t{o['R']}\t{o['fb']}\t{max(D)/D[0]:.3f}\t{sum(D)/D[0]:.2f}\t{o['prods']}\t{o['prods']/(3*k+1):.2f}", flush=True)
print("\nmode\tbeta\tR=a+b*log2k (a,b)\tspread of R/log2k on [16,200]\tverdict")
for mode in ("itin", "height"):
    ks = [k for k in K if k >= 16]; y = [res[(mode, k)] for k in ks]
    _, beta = fit([math.log(k) for k in ks], [math.log(v) for v in y]); a, b = fit([math.log2(k) for k in ks], y)
    rat = [v/math.log2(k) for k, v in zip(ks, y)]; sp = max(rat)/min(rat)
    v = "consistent with log k" if beta <= 0.25 and sp <= 2 else "polynomial" if beta >= 0.5 else "inconclusive at this range"
    print(f"{mode}\t{beta:.3f}\t({a:.2f}, {b:.2f})\t{sp:.2f}\t{v}")
