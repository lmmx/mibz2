"""Numerical check of the copy-offset recurrence on one capture block (build-free).
Convention of captures/load.py: R[k] = walk[k] is the row of text position k, L[R[k]] = text[k],
R[k+1] = psi[R[k]]. For text[i+1..i+l] == text[j+1..j+l], with d_k = R[j+k] - R[i+k] and
c = text[i+k+1], claim: d_{k+1} = d_k + sign * #(L bytes != c strictly between R[i+k+1] and R[j+k+1])."""
import sys
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/explorations/paid-inversion-climb/captures")
from load import blocks, load
B = load(blocks()[0])
L = np.asarray(B.L); R = np.asarray(B.walk).astype(np.int64); T = np.asarray(B.text); n = B.n
rng = np.random.default_rng(1)
ok = bad = 0
# find repeat pairs via 12-byte hash buckets
h = np.zeros(n - 16, np.uint64)
for t in range(12):
    h = h * np.uint64(257) + T[t:n - 16 + t].astype(np.uint64)
order = np.argsort(h, kind="stable")
same = np.flatnonzero(h[order][1:] == h[order][:-1])
for s in rng.choice(same, size=min(4000, len(same)), replace=False):
    i, j = int(order[s]), int(order[s + 1])
    for k in range(0, 10):          # steps k -> k+1 need text[i+k+1] == text[j+k+1]
        if T[i + k + 1] != T[j + k + 1]:
            break
        a, b = R[i + k], R[j + k]
        a1, b1 = R[i + k + 1], R[j + k + 1]
        c = T[i + k + 1]
        lo, hi = (a1, b1) if a1 < b1 else (b1, a1)
        non_c = int((L[lo + 1:hi] != c).sum())
        d, d1 = b - a, b1 - a1
        pred = d + (non_c if d > 0 else -non_c)
        if pred == d1 and np.sign(d) == np.sign(d1):
            ok += 1
        else:
            bad += 1
print("steps checked", ok + bad, "recurrence holds", ok, "fails", bad)
