"""Model (ii) with DETECTION accounting. P8 builds Open's bands; thin runs are then removed by band-table surgery.
For a candidate class C (thin runs with w >= WMIN, not p's run) run the exact independent-pick greedy for at most
K rounds and record per round: cumulative surgery+saving net (price_contract), evaluations needed (round 0: all
class candidates; round r > 0: class candidates whose exact marginal changed -- a LOWER bound on re-evaluations),
and verify the round's summed per-pick surgery counts against an exact band-table diff (created / new words /
new word bytes). Also: one-shot removal of every individually profitable class candidate (exact final diff).
Usage: python3 contract2.py WMIN K ID [ID ...]"""
import sys, json, time
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R3/adaptive-retained-set')
import arsim as S
from joint import touch_sets

KEYS = ('d_bands', 'd_m', 'd_long', 'created', 'new_words', 'new_word_bytes')


def diff_counts(c, A0, A2):
    """exact surgery counts turning band table A0 (rows R) into A2 (rows R2 subset of R)"""
    n = len(c.L)
    ell0 = np.full(n, -1, np.int64); ell0[A0['_rows']] = A0['_ell']
    bs0 = np.zeros(n, bool); bs0[A0['_rows'][A0['_bs']]] = True
    s = A2['_rows'][A2['_bs']]; l = A2['_ell'][A2['_bs']]
    cw = l != ell0[s]
    cr = (~bs0[s]) | cw
    return int(cr.sum()), int(cw.sum()), int(l[cw].sum())


def price_tot(d):
    return float(S.price_contract(d))


def run(c, wmin, K):
    R = c.open_mask()
    A0 = S.analyse(c, R, detail=True)
    prev_sig = None
    cum = 0.0
    out = []
    Aprev = A0
    for rd in range(K):
        mg = S.marginals(c, R)
        cls = mg['ok'] & (c.ln >= wmin)
        pr = S.price_contract(mg)
        sig = np.stack([mg[k] for k in KEYS], 1)
        if prev_sig is None:
            ev = int(cls.sum())
        else:
            ev = int((cls & (~prev_ok | (sig != prev_sig).any(1))).sum())
        prev_sig, prev_ok = sig, cls.copy()
        cand = np.flatnonzero(cls & (pr < 0))
        if len(cand) == 0:
            out.append(dict(round=rd, evals=ev, picks=0, cum_net=cum))
            break
        if rd == 0:
            # one-shot: every individually profitable class candidate at once (exact final diff)
            keep = np.add.reduceat(R.astype(np.int64), c.st) == c.ln
            keep[cand] = False
            A1 = S.analyse(c, c.mask_from_runs(keep), detail=True)
            cr, nw, nb = diff_counts(c, A0, A1)
            d1 = dict(d_m=A1['m'] - A0['m'], d_long=A1['long_visits'] - A0['long_visits'], d_bands=A1['bands'] - A0['bands'],
                      created=cr, new_words=nw, new_word_bytes=nb)
            oneshot = dict(net=price_tot(d1), runs=int(len(cand)), **{k: int(v) for k, v in d1.items()})
        cand = cand[np.argsort(pr[cand], kind='stable')]
        ts = touch_sets(c, mg, cand)
        used = np.zeros(int(R.sum()) + 2, bool)
        pick = []
        for k, t in zip(cand, ts):
            if used[t].any():
                continue
            used[t] = True
            pick.append(k)
        pick = np.array(pick)
        whole = np.add.reduceat(R.astype(np.int64), c.st) == c.ln
        keep = whole.copy(); keep[pick] = False
        R = c.mask_from_runs(keep)
        A2 = S.analyse(c, R, detail=True)
        cr, nw, nb = diff_counts(c, Aprev, A2)
        summed = (int(mg['created'][pick].sum()), int(mg['new_words'][pick].sum()), int(mg['new_word_bytes'][pick].sum()))
        assert (cr, nw, nb) == summed, (rd, (cr, nw, nb), summed)
        assert A2['m'] - Aprev['m'] == int(mg['d_m'][pick].sum())
        cum += float(pr[pick].sum())
        out.append(dict(round=rd, evals=ev, picks=int(len(pick)), cum_net=cum, rm_w=np.bincount(c.ln[pick], minlength=17)[1:].tolist()))
        Aprev = A2
    # batched alternative: final R directly from Open's table (exact final diff)
    cr, nw, nb = diff_counts(c, A0, Aprev)
    dF = dict(d_m=Aprev['m'] - A0['m'], d_long=Aprev['long_visits'] - A0['long_visits'], d_bands=Aprev['bands'] - A0['bands'],
              created=cr, new_words=nw, new_word_bytes=nb)
    return out, oneshot, dict(net=price_tot(dF), **{k: int(v) for k, v in dF.items()}), A0


def main(wmin, K, ids):
    for i in ids:
        t0 = time.time()
        c = S.Ctx(i)
        out, oneshot, batched, A0 = run(c, wmin, K)
        thin = (c.ln <= 16)
        print(json.dumps(dict(block=i, wmin=wmin, m=int(A0['m']), bands0=int(A0['bands']), thin_runs=int(thin.sum()),
                              class_runs=int((thin & (c.ln >= wmin)).sum()), oneshot=oneshot, batched_final=batched,
                              rounds=[dict(r=o['round'], evals=o['evals'], picks=o['picks'], cum_net=round(o['cum_net'])) for o in out],
                              rm_w_total=np.sum([o.get('rm_w', [0] * 16) for o in out], 0).tolist(), sec=round(time.time() - t0, 1))), flush=True)


if __name__ == '__main__':
    main(int(sys.argv[1]), int(sys.argv[2]), [int(x) for x in sys.argv[3:]])
