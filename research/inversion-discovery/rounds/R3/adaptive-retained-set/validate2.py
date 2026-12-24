"""Validate the model-(ii) counts (created band records, new words, new word bytes) of arsim.marginals against
a direct comparison of the band tables of R and R minus U, on random + cheapest candidate runs."""
import sys, json
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R3/adaptive-retained-set')
import arsim as S

def bands(A):
    rows, ell, bs = A['_rows'], A['_ell'], A['_bs']
    return rows[bs], ell[bs], dict(zip(rows.tolist(), ell.tolist()))

for i in [int(x) for x in sys.argv[2:]]:
    rng = np.random.default_rng(7)
    c = S.Ctx(i)
    R = c.open_mask()
    A = S.analyse(c, R, detail=True)
    b0r, b0l, ell0 = bands(A)
    s0 = set(zip(b0r.tolist(), b0l.tolist()))
    mg = S.marginals(c, R)
    okr = np.flatnonzero(mg['ok'])
    pr = S.price_contract(mg)
    samp = np.unique(np.concatenate((rng.choice(okr, int(sys.argv[1]), replace=False), okr[np.argsort(pr[okr])[:30]])))
    bad = 0
    for k in samp:
        keep = c.ln <= 16; keep = keep.copy(); keep[k] = False
        A2 = S.analyse(c, c.mask_from_runs(keep), detail=True)
        r2, l2, _ = bands(A2)
        cr = sum(1 for a, b in zip(r2.tolist(), l2.tolist()) if (a, b) not in s0)
        nw = [(a, b) for a, b in zip(r2.tolist(), l2.tolist()) if ell0[a] != b]
        got = (int(mg['created'][k]), int(mg['new_words'][k]), int(mg['new_word_bytes'][k]))
        exp = (cr, len(nw), sum(b for _, b in nw))
        if got != exp:
            bad += 1
            if bad <= 3: print('MISMATCH', i, k, got, exp)
    print(json.dumps(dict(block=i, sampled=int(len(samp)), mismatches=bad)))
