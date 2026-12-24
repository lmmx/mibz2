"""Joint (exact) P8-priced effect of retained-set changes on one block:
  (a) global LIMIT masks L = 8, 12, 14, 15, 20, 24, 32;
  (b) remove ALL individually profitable runs at once (no independence filter);
  (c) iterated greedy ORACLE: each round, recompute exact marginals on the current R, take profitable runs in
      order of net with disjoint touch sets (independent => deltas add exactly), apply, repeat.
Every reported delta is from a full recomputation (arsim.analyse), never from summed marginals.
Usage: python3 joint.py STEP PASS1(0/1) ID [ID ...]"""
import sys, json, time
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R3/adaptive-retained-set')
import arsim as S


def dprice(a, b, step, p1):
    d = {'d_m': b['m'] - a['m'], 'd_long': b['long_visits'] - a['long_visits'], 'd_bands': b['bands'] - a['bands'],
         'd_steps': b['steps'] - a['steps'], 'd_frags': b['frags'] - a['frags']}
    return float(S.price(d, step, p1)), d


def touch_sets(c, mg, cand):
    A = mg['_A']
    rows, rho = A['_rows'], A['_rho']
    m = len(rows)
    rid = c.runid[rows]
    tk = rid[rho]
    # predecessors grouped by target run
    P = np.flatnonzero(np.isin(tk, cand) & (rid != tk))
    order = np.argsort(tk[P], kind='stable')
    P = P[order]
    keys = tk[P]
    first = np.full(c.nruns, -1, np.int64)
    u_r, u_i = np.unique(rid, return_index=True)
    first[u_r] = u_i
    starts = np.searchsorted(keys, cand, 'left')
    ends = np.searchsorted(keys, cand, 'right')
    out = []
    for k, s0, e0 in zip(cand, starts, ends):
        f0 = first[k]
        U = np.arange(f0 - 1, f0 + c.ln[k] + 1)
        pp = P[s0:e0]
        t = np.concatenate((U, pp - 1, pp, pp + 1))
        t = t[(t >= 0) & (t < m)]
        out.append(t)
    return out


def greedy(c, step, p1, rounds=40):
    R = c.open_mask()
    base = S.analyse(c, R)
    cur = base
    log = []
    for rd in range(rounds):
        mg = S.marginals(c, R)
        pr = S.price(mg, step, p1)
        cand = np.flatnonzero(mg['ok'] & (pr < 0))
        if len(cand) == 0:
            break
        cand = cand[np.argsort(pr[cand], kind='stable')]
        ts = touch_sets(c, mg, cand)
        used = np.zeros(cur['m'] + 2, bool)
        pick = []
        pred_sum = 0.0
        for k, t in zip(cand, ts):
            if used[t].any():
                continue
            used[t] = True
            pick.append(k)
            pred_sum += pr[k]
        keep = np.zeros(c.nruns, bool)
        whole = np.add.reduceat(R.astype(np.int64), c.st) == c.ln
        keep[:] = whole
        keep[np.array(pick)] = False
        R2 = c.mask_from_runs(keep)
        new = S.analyse(c, R2)
        realized, _ = dprice(cur, new, step, p1)
        log.append(dict(round=rd, cand=int(len(cand)), picked=len(pick), predicted_ns=round(pred_sum, 1),
                        realized_ns=round(realized, 1)))
        R, cur = R2, new
    net, d = dprice(base, cur, step, p1)
    return R, cur, net, d, log


def main(step, p1, ids):
    for i in ids:
        t0 = time.time()
        c = S.Ctx(i)
        R0 = c.open_mask()
        base = S.analyse(c, R0)
        res = dict(block=i, step=step, pass1=p1, m=base['m'], bands=base['bands'], steps=base['steps'],
                   long=base['long_visits'], frags=base['frags'])
        lim = {}
        for L in (8, 12, 14, 15, 20, 24, 32):
            a = S.analyse(c, c.open_mask(L))
            net, d = dprice(base, a, step, p1)
            lim[L] = dict(net_ns=round(net, 1), **{k: int(v) for k, v in d.items()})
        res['limits'] = lim
        mg = S.marginals(c, R0)
        pr = S.price(mg, step, p1)
        prof = mg['ok'] & (pr < 0)
        keep = (c.ln <= 16) & ~prof
        a = S.analyse(c, c.mask_from_runs(keep))
        net, d = dprice(base, a, step, p1)
        res['all_singles'] = dict(runs=int(prof.sum()), sum_marginal_ns=round(float(pr[prof].sum()), 1),
                                  net_ns=round(net, 1), **{k: int(v) for k, v in d.items()})
        R, cur, net, d, log = greedy(c, step, p1)
        removed = (c.ln <= 16) & ~(np.add.reduceat(R.astype(np.int64), c.st) == c.ln)
        res['greedy'] = dict(runs=int(removed.sum()), net_ns=round(net, 1), **{k: int(v) for k, v in d.items()},
                             rounds=log)
        np.save(f'/home/user/mibz2/research/inversion-discovery/rounds/R3/adaptive-retained-set/out/greedy_removed_{i:03d}_{step}_{int(p1)}.npy', removed)
        res['sec'] = round(time.time() - t0, 1)
        print(json.dumps(res), flush=True)


if __name__ == '__main__':
    step = float(sys.argv[1])
    p1 = bool(int(sys.argv[2]))
    main(step, p1, [int(x) for x in sys.argv[3:]])
