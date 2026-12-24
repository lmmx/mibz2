"""Check: under M_W (unrestricted state over records 0..k+W), a decision is decidable at k+W when its deciding
content lies in the PAST or within W ahead (signed dep <= W), not only |dep| <= W. Also re-check Law A incl. first
occurrences, on fresh blocks."""
import sys, json
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import numpy as np
import blocks as B
fit, held = B.split()
ids = [int(x) for x in sys.argv[1:]]
WS = [0, 1, 16, 64, 1024]
tot = {}
for i in ids:
    b = B.load(i)
    n, L = b.n, b.L
    st, ln, by = b.runs()
    nr = len(st)
    run_of = np.repeat(np.arange(nr, dtype=np.int64), ln)
    # Law A incl. first occurrences (vectorless loop over runs, fine for ~60K runs)
    used = sorted(set(by.tolist()))
    lst = list(used); last = {}; bad = 0
    for k, c in enumerate(by.tolist()):
        r = lst.index(c)
        if c in last:
            pred = sum(1 for v in last.values() if v > last[c])
        else:
            pred = len(last) + sum(1 for u in used if u < c and u not in last)
        bad += int(pred != r)
        if r:
            del lst[r]; lst.insert(0, c)
        last[c] = k
    R = b.open_retained(16)
    rows = np.flatnonzero(R)
    psi = b.psi(); lf = b.lf()
    dep = run_of[psi[rows]] - run_of[rows]
    thick = np.flatnonzero(ln > 16)
    dpx = run_of[lf[st[thick]]] - thick
    rec = dict(block=i, held=i in held, runs=nr, lawA_bad=bad, lawA_checked=nr,
               LIT_past=float(np.mean(dep < 0)), LIT_same_run=float(np.mean(dep == 0)),
               PIDX_past=float(np.mean(dpx < 0)))
    for W in WS:
        rec[f'LIT_abs<={W}'] = float(np.mean(np.abs(dep) <= W))
        rec[f'LIT_signed<={W}'] = float(np.mean(dep <= W))
        rec[f'PIDX_abs<={W}'] = float(np.mean(np.abs(dpx) <= W))
        rec[f'PIDX_signed<={W}'] = float(np.mean(dpx <= W))
    print(json.dumps(rec), flush=True)
