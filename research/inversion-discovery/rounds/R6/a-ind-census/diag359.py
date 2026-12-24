"""diagnostic: where do forced head-only steps happen in tfl (block given)?"""
import sys, json, heapq
import numpy as np
sys.path.insert(0, '.')
import geo as G
blk = G.B.load(int(sys.argv[1]))
n = blk.n
st, ln, by = blk.runs()
H = np.zeros(n, bool); H[st] = True
need = ~H
# instrument: wrap Geo.step to log
log = []
orig_step = G.Geo.step
def step(self, c):
    a, b = self.at(c)
    la, lb = self.lam[a], self.lam[b]
    out = orig_step(self, c)
    log.append((c, out[0], out[1], la, lb))
    return out
G.Geo.step = step
rem = np.full(n, G.BIG, np.int64)
g, res = G.run_policy(blk, 'tfl', need, rem)
print(json.dumps({k: res[k] for k in ['steps','forced','paid','not_reducing','equal']}))
nopre = np.concatenate(([0], np.cumsum(need)))
# classify each logged step: head-only cell?
ho = np.array([nopre[c] - nopre[c - mu] == 0 for (c, mu, k, la, lb) in log])
idx = np.flatnonzero(ho)
print('head-only steps', len(idx), 'first at step', idx[:5], 'last', idx[-5:])
# histogram of rows of forced steps
rows = np.array([log[i][0] for i in idx])
print('forced rows quantiles', np.quantile(rows, [0, .1, .5, .9, 1]).astype(int))
mus = np.array([log[i][1] for i in idx])
print('forced cell widths quantiles', np.quantile(mus, [0, .5, .9, .99, 1]))
kinds = np.bincount(np.array([log[i][2] for i in idx]), minlength=3)
print('forced kinds (bot-wins la>lb, top-wins la<lb, equal)', kinds)
# runs of consecutive forced steps
br = np.flatnonzero(np.diff(idx) != 1)
seg = np.diff(np.concatenate(([-1], br, [len(idx) - 1])))
print('forced streaks: count', len(seg), 'max', seg.max(), 'mean', round(seg.mean(), 1))
# bytes of the region: F byte at forced rows
F = blk.F()
vals, cnts = np.unique(F[rows], return_counts=True)
o = np.argsort(-cnts)[:8]
print('F bytes at forced rows', [(chr(v) if 32 <= v < 127 else v, int(c)) for v, c in zip(vals[o], cnts[o])])
L = blk.L
vals, cnts = np.unique(L[rows - 1], return_counts=True)
o = np.argsort(-cnts)[:8]
print('L bytes at forced rows-1', [(chr(v) if 32 <= v < 127 else v, int(c)) for v, c in zip(vals[o], cnts[o])])
