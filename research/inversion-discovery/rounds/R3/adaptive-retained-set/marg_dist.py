"""Marginal-cost distribution of removing ONE thin run from Open's R, at P8 prices (exact deltas from
arsim.marginals, validated against recomputation in validate.py). Saves per-run arrays + features to
out/marg_<id>.npz and prints one JSON summary line per block.
Usage: python3 marg_dist.py ID [ID ...]   (<= 8 blocks)"""
import sys, json, time, os
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R3/adaptive-retained-set')
import arsim as S

OUT = '/home/user/mibz2/research/inversion-discovery/rounds/R3/adaptive-retained-set/out'
os.makedirs(OUT, exist_ok=True)
SETS = [('s1.15', 1.15, False), ('s1.433', 1.433, False), ('s1.15+p1', 1.15, True), ('s1.433+p1', 1.433, True)]


def features(c, R, mg):
    A = mg['_A']
    rows, ell, rho, bs = A['_rows'], A['_ell'], A['_rho'], A['_bs']
    m = len(rows)
    rid = c.runid[rows]
    nr = c.nruns
    bandid = np.cumsum(bs) - 1
    tk = rid[rho]
    f = {}
    k = np.arange(nr)
    thin = c.ln <= 16
    f['w'] = c.ln.copy()
    f['c'] = c.ch.copy()
    lt = np.concatenate(([True], ~thin[:-1]))      # left neighbour thick (or none)
    rt = np.concatenate((~thin[1:], [True]))
    f['iso'] = lt & rt
    # bands inside U
    f['nbU'] = np.bincount(rid, bs.astype(np.int64), nr)
    ellU_min = np.full(nr, 10**9, np.int64); np.minimum.at(ellU_min, rid, ell)
    ellU_max = np.zeros(nr, np.int64); np.maximum.at(ellU_max, rid, ell)
    f['ellU_min'], f['ellU_max'] = ellU_min, ellU_max
    # predecessors: x with rho(x) in U
    pb = np.unique(tk * (m + 1) + bandid)            # distinct (U, pred band)
    f['predbands'] = np.bincount(pb // (m + 1), minlength=nr)
    pe_min = np.full(nr, 10**9, np.int64); np.minimum.at(pe_min, tk, ell)
    pe_max = np.zeros(nr, np.int64); np.maximum.at(pe_max, tk, ell)
    f['pell_min'], f['pell_max'] = pe_min, pe_max
    # previous / next run of the same byte (in L order): thick?
    o = np.lexsort((c.st, c.ch))
    prev_same = np.full(nr, -1, np.int64); next_same = np.full(nr, -1, np.int64)
    sameb = c.ch[o][1:] == c.ch[o][:-1]
    prev_same[o[1:][sameb]] = o[:-1][sameb]
    next_same[o[:-1][sameb]] = o[1:][sameb]
    f['prevc_thick'] = np.where(prev_same >= 0, ~thin[np.maximum(prev_same, 0)], True)
    f['nextc_thick'] = np.where(next_same >= 0, ~thin[np.maximum(next_same, 0)], True)
    # band that contains U's rows: is its domain exactly U?  (U first row start, no other start, row after U start or not R)
    first = np.full(nr, -1, np.int64)
    u_r, u_i = np.unique(rid, return_index=True)
    first[u_r] = u_i
    nxt = first + c.ln
    after_start = np.ones(nr, bool)
    ok = (first >= 0) & (nxt < m)
    nn = np.minimum(nxt, m - 1)
    after_start[ok] = bs[nn[ok]] | (rows[nn[ok]] != c.st[ok] + c.ln[ok])
    f['U_whole_band'] = (f['nbU'] == 1) & np.where(first >= 0, bs[np.maximum(first, 0)], False) & after_start
    # predecessor band exact: one pred band whose size equals w
    bsize = np.bincount(bandid)
    pb_k, pb_b = pb // (m + 1), pb % (m + 1)
    one = f['predbands'] == 1
    pbsz = np.zeros(nr, np.int64)
    pbsz[pb_k] = bsize[pb_b]                         # meaningful where predbands == 1
    f['pred_exact'] = one & (pbsz == c.ln)
    f['pred_lit'] = pe_max == 1                      # all predecessors are literal visits
    return f


def main(ids):
    for i in ids:
        t0 = time.time()
        c = S.Ctx(i)
        R = c.open_mask()
        mg = S.marginals(c, R)
        f = features(c, R, mg)
        ok = mg['ok']
        base = mg['base']
        out = dict(block=i, n=c.n, m=base['m'], r=c.nruns, bands=base['bands'], steps=base['steps'],
                   long_visits=base['long_visits'], frags=base['frags'], cand=int(ok.sum()), selffeed=int(mg['selffeed'].sum()))
        save = {kk: v for kk, v in mg.items() if kk.startswith('d_')}
        save.update(f)
        save['ok'] = ok
        for nm, st, p1 in SETS:
            pr = S.price(mg, st, p1)
            save['net_' + nm] = pr
            prof = ok & (pr < 0)
            out[nm] = dict(profitable=int(prof.sum()), visits=int(-mg['d_m'][prof].sum()),
                           net_ns=round(float(pr[prof].sum()), 1),
                           frac_visits=round(float(-mg['d_m'][prof].sum()) / base['m'], 4))
        # width-class breakdown at s1.433 no pass1
        pr = save['net_s1.433']
        wc = {}
        for lo, hi in ((1, 1), (2, 2), (3, 4), (5, 8), (9, 16)):
            sel = ok & (c.ln >= lo) & (c.ln <= hi)
            if sel.sum() == 0:
                continue
            wc[f'{lo}-{hi}'] = dict(runs=int(sel.sum()), dband=round(float(mg['d_bands'][sel].mean()), 3),
                                    dstep=round(float(mg['d_steps'][sel].mean()), 2), dlong=round(float(mg['d_long'][sel].mean()), 3),
                                    net_mean=round(float(pr[sel].mean()), 2), net_p10=round(float(np.percentile(pr[sel], 10)), 2),
                                    prof=int((pr[sel] < 0).sum()))
        out['by_width_s1.433'] = wc
        al = ok & f['U_whole_band'] & f['pred_exact']
        out['aligned'] = dict(runs=int(al.sum()), visits=int(c.ln[al].sum()),
                              dband_mean=round(float(mg['d_bands'][al].mean()), 3) if al.any() else None,
                              dstep_mean=round(float(mg['d_steps'][al].mean()), 3) if al.any() else None,
                              net_mean=round(float(pr[al].mean()), 2) if al.any() else None,
                              prof=int((al & (pr < 0)).sum()))
        hist_edges = [-1e9, -40, -20, -10, -5, 0, 5, 10, 20, 40, 80, 1e12]
        out['net_hist_s1.433'] = np.histogram(pr[ok], bins=hist_edges)[0].tolist()
        np.savez_compressed(f'{OUT}/marg_{i:03d}.npz', **save)
        out['sec'] = round(time.time() - t0, 1)
        print(json.dumps(out), flush=True)


if __name__ == '__main__':
    main([int(x) for x in sys.argv[1:]])
