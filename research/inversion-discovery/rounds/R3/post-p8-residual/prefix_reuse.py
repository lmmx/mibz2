"""R3 post-p8-residual: row-order PREFIX REUSE between consecutive P8 bands (counting screen).

P8 simulates each band-start path y_j = psi^j(x0), j = 1..w-1, independently: steps = sum_B (w_B - 1).
Changed premise: walk bands in row order and keep the previous band's path (rows, F-piece ids, per-step margins).
Band B' (first row x') can take the steps of B (last row x_last = x0 + dr_B) shifted by g = x' - x_last for as long
as the whole row interval [x_last, x'] moves rigidly under psi, i.e. for steps i = 1..j*-1 where
    j* = first i >= 1 with an L-run head among rows (P_i, P_i + g],  P_i = psi^i(x_last).
(Rigid motion of [x_last, x'] at step i  <=>  rows psi^i(x_last) .. psi^i(x_last)+g lie in one L run.)
Then B' needs only steps j*..w'-1 of its own: steps' = max(0, w' - j*), restarting from the next F-piece.
Counts reported per block: P8 steps (no reuse), steps with reuse, the distribution of reused lengths, and the
same restricted to row-adjacent bands (g = 1). Bands exactly as principal/screens/band_sim.py.
ANALYSIS ORACLES: sa / isa (counting only)."""
import sys, json
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B

def run(i, limit=16):
    b = B.load(i); n = b.n
    sa = b.sa.astype(np.int64); isa = b.isa(); L = b.L
    st, ln, ch = b.runs()
    R = b.open_retained(limit)
    rowsR = np.flatnonzero(R); m = len(rowsR)
    tR = sa[rowsR]; pos = np.sort(tR)
    k = np.searchsorted(pos, tR, side='right')
    nxt = np.where(k < m, pos[np.minimum(k, m - 1)], pos[0] + n)
    w = nxt - tR
    head = np.zeros(n, bool); head[st] = True
    Ht = head[isa].astype(np.int64)
    CH = np.concatenate(([0], np.cumsum(np.concatenate((Ht, Ht)))))
    F = np.sort(L, kind='stable')
    a, a2 = rowsR[:-1], rowsR[1:]
    same = (a2 == a + 1) & (w[:-1] == w[1:]) & ((CH[tR[1:] + w[1:]] - CH[tR[1:] + 1]) == 0) & (F[a] == F[a2])
    bst = np.flatnonzero(np.concatenate(([True], ~same)))          # band start indices into rowsR
    bend = np.append(bst[1:], m) - 1                                # band last index
    x0 = rowsR[bst]; wB = w[bst]
    steps0 = int((wB - 1).sum())
    # predecessor: previous band's last row
    xl = rowsR[bend[:-1]]                                           # last row of band b (b = 0..nb-2)
    xp = x0[1:]                                                     # first row of band b+1
    g = xp - xl
    wn = wB[1:]
    HR = np.concatenate(([0], np.cumsum(head.astype(np.int64))))   # heads among rows < k
    tl = sa[xl]
    # j* per pair: iterate steps i = 1.. over active pairs (only while i < wn, beyond that reuse is capped)
    jstar = np.full(len(xp), 0, np.int64)
    active = np.flatnonzero(wn > 1)
    i = 1
    while len(active):
        P = isa[(tl[active] + i) % n]
        hi = P + g[active]
        ok = hi < n
        cnt = np.where(ok, HR[np.minimum(hi, n - 1) + 1] - HR[P + 1], 1)
        brk = cnt > 0
        jstar[active[brk]] = i
        cont = active[~brk]
        # reuse capped at w' - 1 steps: pairs whose interval stays rigid through step w'-1 need no own steps
        done = cont[i >= wn[cont] - 1]
        jstar[done] = wn[done]                                      # full reuse (no own step)
        active = cont[i < wn[cont] - 1]
        i += 1
    reuse = np.minimum(np.maximum(jstar - 1, 0), wn - 1)            # steps 1..j*-1 reused
    own = (wn - 1) - reuse
    steps_reuse = int((wB[0] - 1) + own.sum())
    adj = g == 1
    out = dict(block=i, n=int(n), m=int(m), bands=int(len(bst)), steps_p8=steps0, steps_prefix_reuse=steps_reuse,
               ratio=steps_reuse / max(steps0, 1),
               pairs=int(len(xp)), pairs_adjacent=int(adj.sum()),
               steps_reused_adjacent=int(reuse[adj].sum()), steps_reused_gap=int(reuse[~adj].sum()),
               long_bands=int((wB > 16).sum()))
    # distribution of reuse fraction on long bands (w' > 16)
    lg = wn > 16
    if lg.any():
        fr = reuse[lg] / (wn[lg] - 1)
        out['long_reuse_frac_hist_0_.25_.5_.75_1'] = np.histogram(fr, bins=[0, 1e-9, .25, .5, .75, 1.0000001])[0].tolist()
        out['long_steps_p8'] = int((wn[lg] - 1).sum()); out['long_steps_reuse'] = int(own[lg].sum())
    return out

if __name__ == '__main__':
    for a in sys.argv[1:]:
        r = run(int(a)); r['block'] = int(a)
        print(json.dumps(r), flush=True)
