import sys, time
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/map/census-text')
import blocks as B
import ct
t0 = time.time()
b = B.load(int(sys.argv[1]))
isa = b.isa()
LPF, SRC, DIST = ct.lpf(b.sa, b.lcp)
st, ln = ct.greedy(LPF)
t1 = time.time()
print('n', b.n, 'z', len(st), 'lpf+greedy s', round(t1 - t0, 2))
# interval sizes for copies
cp = LPF[st] > 0
x = isa[st[cp]]; l = ln[cp]
lv = ct.sparse_table(b.lcp.astype(np.int32))
n = b.n
lo = x.copy(); hi = x.copy()
for j in reversed(range(len(lv))):
    s = 1 << j
    idx = np.flatnonzero(lo - s >= 0)
    ok = lv[j][lo[idx] - s + 1] >= l[idx]
    lo[idx[ok]] -= s
    idx = np.flatnonzero(hi + s <= n - 1)
    ok = lv[j][hi[idx] + 1] >= l[idx]
    hi[idx[ok]] += s
sz = hi - lo + 1
print('interval sizes: sum', int(sz.sum()), 'max', int(sz.max()), 'p50', int(np.median(sz)), 'p99', int(np.percentile(sz, 99)), 's', round(time.time() - t1, 2))
