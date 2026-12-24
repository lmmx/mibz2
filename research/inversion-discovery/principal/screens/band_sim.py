"""P8 screen: cost of building Open's G-bands by forward simulation (no arena / Rauzy / seal).
For each maximal G-band (census-tour definition: R-consecutive a, a+1 with equal return word W and
G(a+1) = G(a) + 1) count the thick steps (w - 1) a forward simulation from its first row must take.
Analysis oracles: sa / isa (counting only). Output: one JSON line per block."""
import sys, json
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B

def screen(i, limit=16, b=None):
    b = b or B.load(i); n = b.n
    sa = b.sa.astype(np.int64); isa = b.isa(); L = b.L
    st, ln, ch = b.runs()
    R = b.open_retained(limit)
    rowsR = np.flatnonzero(R); m = len(rowsR)
    tR = sa[rowsR]                                  # times of R rows, row order
    pos = np.sort(tR)                               # R visit times
    k = np.searchsorted(pos, tR, side='right')
    nxt = np.where(k < m, pos[np.minimum(k, m - 1)], pos[0] + n)
    w = nxt - tR                                    # return word length per R row
    head = np.zeros(n, bool); head[st] = True       # L-run head rows
    Ht = head[isa].astype(np.int64)                 # by text position
    CH = np.concatenate(([0], np.cumsum(np.concatenate((Ht, Ht)))))  # cyclic prefix count, length 2n+1
    F = np.sort(L, kind='stable')
    # boundary between R-consecutive a = rowsR[j], a' = rowsR[j+1]
    a, a2 = rowsR[:-1], rowsR[1:]
    wa, wa2 = w[:-1], w[1:]
    t2 = tR[1:]
    # heads among times t2+1 .. t2+w-1  (count = CH[t2+w] - CH[t2+1])
    hc = CH[t2 + wa2] - CH[t2 + 1]
    same = (a2 == a + 1) & (wa == wa2) & (hc == 0) & (F[a] == F[a2])
    start = np.concatenate(([True], ~same))
    bw = w[start]                                   # word length per band (from its first row)
    height = np.diff(np.append(np.flatnonzero(start), m))
    cls = np.where(bw == 1, 0, np.where(bw <= 16, 1, 2))
    out = dict(block=i, limit=limit, n=int(n), m=int(m), r=int(len(st)), strips=int((ln > limit).sum()), bands=int(start.sum()))
    for c, nm in enumerate(('lit', 'short', 'long')):
        sel = cls == c
        out[f'bands_{nm}'] = int(sel.sum())
        out[f'steps_{nm}'] = int((bw[sel] - 1).sum())
        out[f'visits_{nm}'] = int(height[sel].sum())
        out[f'bytes_{nm}'] = int((bw[sel] * height[sel]).sum())
    out['steps_total'] = int((bw - 1).sum())
    # long-band word length distribution (band-weighted)
    lw = bw[cls == 2]
    if len(lw):
        out['long_w_mean'] = float(lw.mean()); out['long_w_p50'] = float(np.median(lw)); out['long_w_p90'] = float(np.percentile(lw, 90)); out['long_w_max'] = int(lw.max())
    out['bytes_check'] = int((w).sum()) == n
    return out

if __name__ == '__main__':
    lims = [int(x) for x in sys.argv[1].split(',')]
    for a in sys.argv[2:]:
        b = B.load(int(a))
        for lim in lims:
            print(json.dumps(screen(int(a), lim, b)), flush=True)
