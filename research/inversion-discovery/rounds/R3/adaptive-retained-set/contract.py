"""Model (ii): P8 builds Open's bands; then thin runs are removed by band-table surgery (no second simulation,
no F-table or pass-1 change). Exact greedy oracle under arsim.price_contract (independent picks per round,
exact recomputation each round; d_m/d_long/d_bands totals checked against analyse()). Detection is NOT charged
here (see the result file). Also reports the cheap classes: aligned tunnels and non-splitting moves.
Usage: python3 contract.py ID [ID ...]"""
import sys, json, time
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R3/adaptive-retained-set')
import arsim as S
from joint import touch_sets
from marg_dist import features


def run(c, mode, rounds=40):
    R = c.open_mask()
    base = S.analyse(c, R)
    acc = dict(net=0.0, created=0, new_words=0, new_word_bytes=0, moves=0, rounds=0)
    for rd in range(rounds):
        mg = S.marginals(c, R)
        pr = S.price_contract(mg)
        ok = mg['ok'] & (pr < 0)
        if mode == 'aligned':
            f = features(c, R, mg)
            ok &= f['U_whole_band'] & f['pred_exact']
        elif mode == 'nonsplit':
            ok &= mg['d_bands'] <= 0
        cand = np.flatnonzero(ok)
        if len(cand) == 0:
            break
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
        acc['net'] += float(pr[pick].sum())
        for kk in ('created', 'new_words', 'new_word_bytes'):
            acc[kk] += int(mg[kk][pick].sum())
        acc['moves'] += len(pick)
        acc['rounds'] = rd + 1
        whole = np.add.reduceat(R.astype(np.int64), c.st) == c.ln
        keep = whole.copy()
        keep[pick] = False
        R = c.mask_from_runs(keep)
    fin = S.analyse(c, R)
    d = {'d_m': fin['m'] - base['m'], 'd_long': fin['long_visits'] - base['long_visits'], 'd_bands': fin['bands'] - base['bands']}
    check = S.VISIT * d['d_m'] + S.SP_L * d['d_long'] + S.WI_B * d['d_bands'] + S.REC * acc['created'] + \
        S.WCOPY * acc['new_words'] + S.WBYTE * acc['new_word_bytes']
    assert abs(check - acc['net']) < 1e-3 * max(1.0, abs(acc['net'])), (check, acc['net'])
    return acc, d, base


def main(ids):
    tot = {}
    msum = 0
    for i in ids:
        t0 = time.time()
        c = S.Ctx(i)
        for mode in ('full', 'nonsplit', 'aligned'):
            acc, d, base = run(c, mode)
            if mode == 'full':
                msum += base['m']
                bands0 = base['bands']
            t = tot.setdefault(mode, dict(net=0.0, created=0, new_words=0, new_word_bytes=0, moves=0, d_m=0, d_long=0, d_bands=0, bands0=0))
            for k in ('net', 'created', 'new_words', 'new_word_bytes', 'moves'):
                t[k] += acc[k]
            for k in ('d_m', 'd_long', 'd_bands'):
                t[k] += d[k]
            t['bands0'] += base['bands']
            print(json.dumps(dict(block=i, mode=mode, net_ns=round(acc['net']), rounds=acc['rounds'], moves=acc['moves'],
                                  created=acc['created'], new_words=acc['new_words'], new_word_bytes=acc['new_word_bytes'], **d)), flush=True)
        print(f'# {i} {time.time()-t0:.1f}s', file=sys.stderr)
    sc = 26567581 / msum
    for mode, t in tot.items():
        print(json.dumps(dict(TOTAL=mode, x1_ms=round(t['net'] * sc / 1e6, 2), dm_pct=round(100 * t['d_m'] / msum, 2),
                              moves=t['moves'], created=t['created'], new_words=t['new_words'], new_word_bytes=t['new_word_bytes'],
                              d_long=t['d_long'], d_bands=t['d_bands'], bands0=t['bands0'], m=msum)))


if __name__ == '__main__':
    main([int(x) for x in sys.argv[1:]])
