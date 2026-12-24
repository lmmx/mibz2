"""Independent recount: d_2 split into strip-strip bigrams vs bigrams touching a gap atom (I-gap or R-block).
Bigram at row y (band order, LF direction) = (bot[y], top[y]); bot[y] = top[psi[y]] if psi[y] is a strip row,
else I-gap id (maximal J runs). Analysis oracle: lf/psi only (counting)."""
import sys, csv, json
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B
cost = {int(r['block']): r for r in csv.DictReader(open('/home/user/mibz2/research/cost-map/results/block-costs.tsv'), delimiter='\t')}
for i in map(int, sys.argv[1:]):
    b = B.load(i); n = b.n
    st, ln, by = b.runs(); r = len(st)
    R = b.open_retained(); psi = b.psi()
    runidx = np.repeat(np.arange(r), ln)
    cb = np.zeros(n, bool); cb[0] = True
    cb[1:] = (R[1:] != R[:-1]) | (~R[1:] & ~R[:-1] & (runidx[1:] != runidx[:-1]))
    comp = np.cumsum(cb) - 1; ncomp = int(comp[-1]) + 1
    cs = np.flatnonzero(cb); cR = R[cs]
    inJ = R[psi]
    jh = inJ.copy(); jh[1:] &= ~inJ[:-1]
    gid = np.cumsum(jh) - 1
    top = comp
    bot = np.where(inJ, ncomp + gid, comp[psi])
    newp = np.ones(n, bool); newp[1:] = (bot[1:] != bot[:-1]) | (top[1:] != top[:-1])
    d2 = int(newp.sum())
    topS = ~cR[top]; botS = ~inJ
    ss = int((newp & topS & botS).sum())
    gap_start = int((newp & ~botS).sum()); gap_end = int((newp & botS & ~topS).sum())
    c = cost.get(i, {})
    steps = int(c.get('steps', c.get('elim_steps', -1)) or -1) if c else -1
    print(json.dumps(dict(id=i, n=n, strips=int((~cR).sum()), d2=d2, d2_ss=ss, gap_Istart=gap_start, gap_Rend=gap_end,
                          steps=steps, cost_keys=list(c.keys())[:30] if steps < 0 else None)), flush=True)
