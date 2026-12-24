"""Band-informed classes of the exact greedy (independent single-run moves per round, exact recomputation):
  full      : any profitable move (as joint.py) -- logs each picked move's (d_bands, d_steps, d_m, net)
  nonsplit  : only moves with d_bands <= 0
  aligned   : only exact tunnels (U is exactly one band; its predecessor rows are exactly one band)
Reports exact totals (full recomputation) and, for 'full', the saving split by the move's d_bands.
Usage: python3 restricted.py STEP P1 ID [ID ...]"""
import sys, json
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R3/adaptive-retained-set')
import arsim as S
from joint import touch_sets, dprice
from marg_dist import features


def run(c, step, p1, mode, rounds=40):
    R = c.open_mask()
    base = S.analyse(c, R)
    cur = base
    moves = []
    for rd in range(rounds):
        mg = S.marginals(c, R)
        pr = S.price(mg, step, p1)
        ok = mg['ok'] & (pr < 0)
        if mode == 'nonsplit':
            ok &= mg['d_bands'] <= 0
        elif mode == 'aligned':
            f = features(c, R, mg)
            ok = mg['ok'] & f['U_whole_band'] & f['pred_exact']
        cand = np.flatnonzero(ok)
        if len(cand) == 0:
            break
        cand = cand[np.argsort(pr[cand], kind='stable')]
        ts = touch_sets(c, mg, cand)
        used = np.zeros(cur['m'] + 2, bool)
        pick = []
        for k, t in zip(cand, ts):
            if used[t].any():
                continue
            used[t] = True
            pick.append(k)
            moves.append((int(mg['d_bands'][k]), int(mg['d_steps'][k]), int(mg['d_m'][k]), int(mg['d_long'][k]), float(pr[k])))
        whole = np.add.reduceat(R.astype(np.int64), c.st) == c.ln
        keep = whole.copy()
        keep[np.array(pick)] = False
        R = c.mask_from_runs(keep)
        cur = S.analyse(c, R)
    net, d = dprice(base, cur, step, p1)
    return net, d, base['m'], np.array(moves) if moves else np.zeros((0, 5))


MODES = ('full', 'nonsplit', 'aligned')


def main(step, p1, ids):
    sc_m = 0
    tot = {}
    allmoves = []
    for i in ids:
        c = S.Ctx(i)
        for mode in MODES:
            net, d, m, mv = run(c, step, p1, mode)
            t = tot.setdefault(mode, dict(net=0.0, d_m=0, d_bands=0, d_steps=0, d_long=0, d_frags=0))
            t['net'] += net
            for k in ('d_m', 'd_bands', 'd_steps', 'd_long', 'd_frags'):
                t[k] += d[k]
            if mode == 'full':
                allmoves.append(mv)
                sc_m += m
    sc = 26567581 / sc_m
    for mode, t in tot.items():
        print(json.dumps(dict(mode=mode, step=step, pass1=p1, x1_ms=round(t['net'] * sc / 1e6, 2), dm_pct=round(100 * t['d_m'] / sc_m, 2),
                              **{k: int(v) for k, v in t.items() if k != 'net'})))
    mv = np.concatenate(allmoves)
    print('# full greedy: saving by the move\'s d_bands (sum of predicted nets at pick time = realized, independent picks)')
    for db in sorted(set(int(x) for x in mv[:, 0])):
        sel = mv[:, 0] == db
        print(json.dumps(dict(d_bands=db, moves=int(sel.sum()), visits=int(-mv[sel, 2].sum()), steps=int(mv[sel, 1].sum()),
                              x1_ms=round(mv[sel, 4].sum() * sc / 1e6, 3))))


if __name__ == '__main__':
    import os
    if os.environ.get('MODES'):
        MODES = tuple(os.environ['MODES'].split(','))
    main(float(sys.argv[1]), bool(int(sys.argv[2])), [int(x) for x in sys.argv[3:]])
