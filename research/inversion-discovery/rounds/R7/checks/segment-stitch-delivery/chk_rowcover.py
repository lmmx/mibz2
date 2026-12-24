"""Replication (independent code) of R7 cycle-certificate's overlap claim against D-stitch: a NON-orbit-local
constructor ("row-covering": p's cycle from p, then every other psi cycle from its minimum row, the last record of
each cycle linked to the first record of the next) passes the D-stitch acceptance test (one K-cycle, z_b records,
bytes = n) on multi-cycle psi, and its output differs from the reference walk.  usage: python3 chk_rowcover.py
"""
import numpy as np
from chk_crafted import psi_of, reference, cycles, craft


def rowcover(L, p, K, rng, maxlen=30):
    n = len(L)
    F = np.sort(L)
    psi = psi_of(L)
    cyc, lens = cycles(psi)
    order = [cyc[p]] + [c for c in range(len(lens)) if c != cyc[p]]
    recs = []  # (start row, rows list)
    for c in order:
        rows = np.flatnonzero(cyc == c)
        x = p if c == cyc[p] else int(rows.min())
        left = lens[c]
        while left > 0:
            l_ = int(min(left, rng.integers(1, maxlen + 1)))
            rr = []
            for _ in range(l_):
                rr.append(x)
                x = psi[x]
            recs.append((rr[0], rr))
            left -= l_
    z = len(recs)
    # chain = list order (the route's own text order); links = next in list, last -> first
    srow = np.array([r[0] for r in recs])
    o = np.argsort(srow)              # record index = start-row order
    pos = np.empty(z, np.int64)
    pos[o] = np.arange(z)
    succ = np.empty(z, np.int64)
    for i in range(z):
        succ[pos[i]] = pos[(i + 1) % z]
    rl = np.array([len(recs[i][1]) for i in o])
    r0 = int(pos[0])
    K = min(K, z)
    anchors = np.unique((r0 + (np.arange(K) * z) // K) % z)
    K = len(anchors)
    flag = np.zeros(z, bool)
    flag[anchors] = True
    aid = {int(a): k for k, a in enumerate(anchors.tolist())}
    seen = np.zeros(z, bool)
    follower = np.full(K, -1)
    sb = np.zeros(K, np.int64)
    steps = 0
    for k, a in enumerate(anchors.tolist()):
        i = a
        while True:
            assert not seen[i]
            seen[i] = True
            steps += 1
            sb[k] += rl[i]
            i = int(succ[i])
            if flag[i]:
                follower[k] = aid[i]
                break
    root = aid[r0]
    chain = [root]
    while follower[chain[-1]] != root and len(chain) <= K:
        chain.append(int(follower[chain[-1]]))
    accepted = len(chain) == K and steps == z and int(sb.sum()) == n
    out = F[np.concatenate([np.array(recs[i][1]) for i in range(z)])]
    return accepted, np.array_equal(out, reference(L, p, n))


rng = np.random.default_rng(7)
tot = acc_multi = acc_multi_wrong = 0
for _ in range(400):
    n = int(rng.integers(30, 600))
    T = rng.integers(97, 100, n).astype(np.uint8)
    Tb = bytes(T) * 2
    rot = sorted(range(n), key=lambda i: (Tb[i:i + n], i))
    Lr = np.array([T[(i - 1) % n] for i in rot], np.uint8)
    p = rot.index(0)
    Lc = craft(Lr, rng, int(rng.integers(1, 4)))
    _, lens = cycles(psi_of(Lc))
    if len(lens) < 2:
        continue
    tot += 1
    a, eq = rowcover(Lc, p, 8, rng)
    acc_multi += int(a)
    acc_multi_wrong += int(a and not eq)
print(dict(multi_cycle_cases=tot, dstitch_accepts=acc_multi, accepted_and_output_differs=acc_multi_wrong))
