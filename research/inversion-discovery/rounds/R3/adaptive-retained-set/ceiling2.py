"""Does the oracle ceiling rise with richer moves? Start from the converged single-run greedy (joint.py output
mask), then exact hill-climbing (each candidate evaluated by full recomputation on the CURRENT R, accepted iff
it lowers the P8 price):
  (a) remove a whole current R-component (2..8 runs, 5..64 rows);
  (b) ADD a thick run (17 <= w <= 32) to R;
then re-run the single-run greedy. Reports the exact total vs Open's R.
Usage: python3 ceiling2.py STEP P1 MAXCAND ID [ID ...]"""
import sys, json, time
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R3/adaptive-retained-set')
import arsim as S
from joint import dprice, touch_sets

OUT = '/home/user/mibz2/research/inversion-discovery/rounds/R3/adaptive-retained-set/out'


def P(c, a, base, step, p1):
    return dprice(base, a, step, p1)[0]


def greedy_from(c, keep, step, p1, base, rounds=40):
    for rd in range(rounds):
        R = c.mask_from_runs(keep)
        mg = S.marginals(c, R)
        pr = S.price(mg, step, p1)
        cand = np.flatnonzero(mg['ok'] & (pr < 0))
        if len(cand) == 0:
            break
        cand = cand[np.argsort(pr[cand], kind='stable')]
        ts = touch_sets(c, mg, cand)
        used = np.zeros(int(R.sum()) + 2, bool)
        for k, t in zip(cand, ts):
            if used[t].any():
                continue
            used[t] = True
            keep[k] = False
    return keep


def main(step, p1, maxc, ids):
    for i in ids:
        t0 = time.time()
        c = S.Ctx(i)
        base = S.analyse(c, c.open_mask())
        removed = np.load(f'{OUT}/greedy_removed_{i:03d}_{step}_{int(p1)}.npy')
        keep = (c.ln <= 16) & ~removed
        cur = S.analyse(c, c.mask_from_runs(keep))
        net0 = P(c, cur, base, step, p1)
        acc_a = acc_b = 0
        # (a) component removals
        inR = keep.copy()
        cs = inR & np.concatenate(([True], ~inR[:-1]))
        cid = np.where(inR, np.cumsum(cs) - 1, -1)
        nc = int(cs.sum())
        crows = np.bincount(cid[inR], c.ln[inR], nc)
        cruns = np.bincount(cid[inR], minlength=nc)
        okc = np.flatnonzero((cruns >= 2) & (cruns <= 8) & (crows >= 5) & (crows <= 64))[:maxc]
        best = P(c, cur, base, step, p1)
        for cc in okc:
            runs = np.flatnonzero(cid == cc)
            if c.prun in runs or not keep[runs].all():
                continue
            k2 = keep.copy(); k2[runs] = False
            a = S.analyse(c, c.mask_from_runs(k2))
            v = P(c, a, base, step, p1)
            if v < best:
                keep, best, acc_a = k2, v, acc_a + 1
        net_a = best
        # (b) thick additions
        th = np.flatnonzero((c.ln >= 17) & (c.ln <= 32))[:maxc]
        for k in th:
            if k == c.prun:
                continue
            k2 = keep.copy(); k2[k] = True
            a = S.analyse(c, c.mask_from_runs(k2))
            v = P(c, a, base, step, p1)
            if v < best:
                keep, best, acc_b = k2, v, acc_b + 1
        net_b = best
        keep = greedy_from(c, keep, step, p1, base)
        fin = S.analyse(c, c.mask_from_runs(keep))
        net_f, d = dprice(base, fin, step, p1)
        print(json.dumps(dict(block=i, m=base['m'], greedy_ns=round(net0), after_components_ns=round(net_a), comp_accepted=acc_a,
                              comp_tested=int(len(okc)), after_thick_adds_ns=round(net_b), adds_accepted=acc_b, adds_tested=int(len(th)),
                              final_ns=round(net_f), **{k: int(v) for k, v in d.items()}, sec=round(time.time() - t0, 1))), flush=True)


if __name__ == '__main__':
    main(float(sys.argv[1]), bool(int(sys.argv[2])), int(sys.argv[3]), [int(x) for x in sys.argv[4:]])
