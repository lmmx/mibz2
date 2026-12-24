"""R3 post-p8-residual, counts for the post-P8 ledger, split by visit class.

Classes (census-tour 1 / 2.2 definitions, tour order from the primary, t_0 = 0):
  0 ident  : literal visit (return word 1 B) inside a maximal literal streak of >= 32 consecutive literal visits
  1 olit   : other literal visit
  2 inline : return word 2..16 B
  3 long   : return word > 16 B
Per block: visits / bytes per class; Pass-1 records attributed to classes (a thin run's record split 1/w over its
rows; thick runs give ceil(w/127) records, kept in a separate 'thick' column); P8 bands (principal band_sim.py
definition: row-adjacent retained rows with equal word length, no L-run head on the younger path, same F byte)
with steps (w_B - 1) and band counts attributed to classes by row shares; literal-band geometry (rows per band).
ANALYSIS ORACLES: sa / isa (counting only). Output: one JSON line per block."""
import sys, json
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B

NC = 4

def run(i, limit=16):
    b = B.load(i); n = b.n
    sa = b.sa.astype(np.int64); isa = b.isa(); L = b.L
    st, ln, ch = b.runs()
    R = b.open_retained(limit)
    rows_t, t_t, lens_t = b.tour(R)               # tour order
    m = len(rows_t)
    lit = lens_t == 1
    # literal streaks in tour order (non-cyclic, census-tour convention)
    d = np.diff(np.concatenate(([0], lit.astype(np.int8), [0])))
    s0 = np.flatnonzero(d == 1); s1 = np.flatnonzero(d == -1)
    slen = s1 - s0
    instreak = np.zeros(m, np.int64)
    # streak length per visit
    lab = np.zeros(m + 1, np.int64)
    np.add.at(lab, s0, slen); np.add.at(lab, s1, -slen)
    sl = np.cumsum(lab)[:m]
    cls_t = np.where(lit, np.where(sl >= 32, 0, 1), np.where(lens_t <= 16, 2, 3))
    cls_row = np.full(n, -1, np.int64); cls_row[rows_t] = cls_t
    out = dict(block=i, n=int(n), m=int(m), r=int(len(st)))
    out['visits'] = np.bincount(cls_t, minlength=NC).tolist()
    out['bytes'] = np.bincount(cls_t, weights=lens_t, minlength=NC).astype(np.int64).tolist()
    # ---- Pass-1 records
    thin = ln <= limit
    rec_thick = int(np.sum((ln[~thin] + 126) // 127))
    out['runs_thin'] = int(thin.sum()); out['runs_thick'] = int((~thin).sum()); out['records_thick'] = rec_thick
    out['records'] = int(thin.sum()) + rec_thick
    # thin-run record attributed 1/w per row
    wrow = np.repeat(ln, ln).astype(np.float64)
    thinrow = np.repeat(thin, ln)
    sel = thinrow & (cls_row >= 0)
    out['rec_attr'] = np.bincount(cls_row[sel], weights=1.0 / wrow[sel], minlength=NC).tolist()
    # width-1 runs by class
    w1 = np.repeat(ln == 1, ln) & (cls_row >= 0)
    out['w1_rows'] = np.bincount(cls_row[w1], minlength=NC).tolist()
    # ---- P8 bands (band_sim.py definition), in row order
    rowsR = np.flatnonzero(R)
    tR = sa[rowsR]; pos = np.sort(tR)
    k = np.searchsorted(pos, tR, side='right')
    nxt = np.where(k < m, pos[np.minimum(k, m - 1)], pos[0] + n)
    w = nxt - tR
    head = np.zeros(n, bool); head[st] = True
    Ht = head[isa].astype(np.int64)
    CH = np.concatenate(([0], np.cumsum(np.concatenate((Ht, Ht)))))
    F = np.sort(L, kind='stable')
    a, a2 = rowsR[:-1], rowsR[1:]
    hc = CH[tR[1:] + w[1:]] - CH[tR[1:] + 1]
    same = (a2 == a + 1) & (w[:-1] == w[1:]) & (hc == 0) & (F[a] == F[a2])
    bst = np.concatenate(([True], ~same))
    bid = np.cumsum(bst) - 1                      # band id per R row (row order)
    nb = int(bst.sum())
    bw = w[bst]; height = np.bincount(bid, minlength=nb)
    out['bands'] = nb
    bcls = np.where(bw == 1, 0, np.where(bw <= 16, 1, 2))
    out['bands_by_wordclass'] = np.bincount(bcls, minlength=3).tolist()
    out['steps_by_wordclass'] = np.bincount(bcls, weights=bw - 1, minlength=3).astype(np.int64).tolist()
    # band count attributed to visit classes by row shares
    crow = cls_row[rowsR]
    out['band_attr'] = np.bincount(crow, weights=1.0 / height[bid], minlength=NC).tolist()
    out['steps_attr'] = np.bincount(crow, weights=(w - 1) / height[bid], minlength=NC).tolist()  # = sum over bands (w_B-1)
    # literal bands: height distribution
    lh = height[bcls == 0]
    out['litband_height_mean'] = float(lh.mean()) if len(lh) else 0.0
    out['litband_height_p50'] = float(np.median(lh)) if len(lh) else 0.0
    out['litband_rows'] = int(lh.sum())
    # Open-sealed-band comparison is not needed here; P8 bands only.
    # ---- per class: literal rows whose L-run has width 1 / thin-run count touched
    out['bytes_check'] = int(lens_t.sum()) == n
    return out

if __name__ == '__main__':
    for a in sys.argv[1:]:
        print(json.dumps(run(int(a))), flush=True)
