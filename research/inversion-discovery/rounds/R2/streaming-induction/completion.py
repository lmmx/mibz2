"""Per-F-bucket completion times (vectorised).  Bucket b's segment [C[b], C[b+1]) has all its top items when the
forward stream passes row C[b+1]-1, and all its image items when the last row with L = b has been read (its count is
known in advance from the MTF counts).  t_b = max of the two.  Reports the share of coordinates (rows) whose bucket
is complete when a fraction f of the stream has been read: the 'induce per bucket on completion' schedule."""
import sys
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B
FR = (0.25, 0.5, 0.75, 0.9, 0.95, 0.99, 0.999)
acc = np.zeros(len(FR)); N = 0
for i in [int(x) for x in sys.argv[1].split(",")]:
    b = B.load(i); n = b.n
    cnt = np.bincount(b.L, minlength=256); C = np.concatenate(([0], np.cumsum(cnt)))
    last = np.full(256, -1); idx = np.arange(n)
    np.maximum.at(last, b.L, idx)
    used = cnt > 0
    t = np.maximum(C[1:] - 1, last)[used]; w = cnt[used]
    share = [float(w[t <= f * n].sum() / n) for f in FR]
    acc += np.array(share) * n; N += n
    big = np.argsort(-cnt)[:5]
    print(i, "complete share by stream fraction", dict(zip(FR, [round(s, 4) for s in share])),
          "| 5 largest buckets (byte, count, last row/n):", [(int(c), int(cnt[c]), round(last[c] / n, 4)) for c in big])
print("ALL", dict(zip(FR, [round(float(a / N), 4) for a in acc])))
