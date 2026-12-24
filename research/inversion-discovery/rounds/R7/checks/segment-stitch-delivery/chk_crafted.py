"""Exactness attack on the stitch's acceptance test and repeat rule (build-free, synthetic + real L).

Reference: bzip2 walks n steps from the primary row whatever the cycle structure: out[t] = F[x_t],
x_0 = p, x_{t+1} = psi[x_t] (psi = stable argsort of L).  Crafted inputs: a real block's L (or a small
synthetic L) with transpositions of unequal bytes (F unchanged, psi's cycle count changes), periodic texts
u^k, and the corner where every anchor lies on p's cycle.

Mechanisms simulated exactly as the candidate states them:
  D0      lanes walk psi from K anchor ROWS (Open-like tagged retained rows: mark + i*m/K, or arbitrary rows),
          stop at the next anchor row, record follower and length; stitch from the root (row p); accept iff
          followers form one K-cycle from the root and lengths sum to n; else if the root chain closes with
          c < n bytes, append one overlapping copy (distance c, length n - c) [repeat rule]; else walk.
  D-stitch with psi-EXACT links: rows tiled into records along every psi cycle; succ = record at psi(end);
          K index anchors in start-row order rooted at p's record; accept iff one K-cycle, steps == z_b,
          bytes == n; otherwise route to the walk.  Counted: how often acceptance passes on a multi-cycle psi
          (must be 0), and whether the repeat rule reproduces the reference when the root chain closes early.
usage: python3 chk_crafted.py > crafted.out
"""
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402


def psi_of(L):
    return np.argsort(L, kind="stable").astype(np.int64)


def reference(L, p, n):
    F = np.sort(L)
    psi = psi_of(L)
    out = np.empty(n, np.uint8)
    x = p
    for t in range(n):
        out[t] = F[x]
        x = psi[x]
    return out


def cycles(psi):
    n = len(psi)
    seen = np.zeros(n, bool)
    cyc = np.full(n, -1, np.int64)
    c = 0
    lens = []
    for s in range(n):
        if seen[s]:
            continue
        x = s
        k = 0
        while not seen[x]:
            seen[x] = True
            cyc[x] = c
            x = psi[x]
            k += 1
        lens.append(k)
        c += 1
    return cyc, lens


def d0(L, p, anchors_rows):
    """walk-shaped lanes from anchor rows (root = p must be an anchor)"""
    n = len(L)
    F = np.sort(L)
    psi = psi_of(L)
    A = list(dict.fromkeys([p] + [int(a) for a in anchors_rows]))
    isA = {a: i for i, a in enumerate(A)}
    K = len(A)
    follower = [-1] * K
    seg_bytes = [None] * K
    for i, a in enumerate(A):
        x = a
        buf = []
        steps = 0
        while True:
            buf.append(F[x])
            x = psi[x]
            steps += 1
            if x in isA or steps > n:
                break
        follower[i] = isA.get(x, -1)
        seg_bytes[i] = np.array(buf, np.uint8)
    chain = [0]
    while True:
        f = follower[chain[-1]]
        if f == 0 or f < 0 or f in chain:
            break
        chain.append(f)
    closed = follower[chain[-1]] == 0
    total = sum(len(seg_bytes[i]) for i in chain)
    if closed and len(chain) == K and total == n:
        return "accept", np.concatenate([seg_bytes[i] for i in chain])
    if closed and total < n:  # repeat rule: root chain is p's whole cycle (exact links)
        u = np.concatenate([seg_bytes[i] for i in chain])
        q, s = divmod(n, len(u))
        return "repeat", np.concatenate([np.tile(u, q), u[:s]])
    return "walk", None


def dstitch_exact_links(L, p, K, rng, maxlen=40):
    """records tile every psi cycle; links psi-exact; returns (accepted, z_b, multi_cycle)"""
    n = len(L)
    psi = psi_of(L)
    cyc, lens = cycles(psi)
    # tile each cycle into records, starting p's cycle at p
    start_rows = []
    rec_len = []
    for c in range(len(lens)):
        x0 = p if cyc[p] == c else int(np.flatnonzero(cyc == c)[0])
        x = x0
        left = lens[c]
        while left > 0:
            l_ = int(min(left, rng.integers(1, maxlen + 1)))
            start_rows.append(x)
            rec_len.append(l_)
            for _ in range(l_):
                x = psi[x]
            left -= l_
    start_rows = np.array(start_rows, np.int64)
    rec_len = np.array(rec_len, np.int64)
    z = len(start_rows)
    o = np.argsort(start_rows)  # record index = start-row order
    sr = start_rows[o]
    rl = rec_len[o]
    row2idx = {int(r): i for i, r in enumerate(sr.tolist())}
    succ = np.empty(z, np.int64)
    for i in range(z):
        x = int(sr[i])
        for _ in range(int(rl[i])):
            x = psi[x]
        succ[i] = row2idx[x]
    r0 = row2idx[p]
    K = min(K, z)
    anchors = np.unique((r0 + (np.arange(K) * z) // K) % z)
    K = len(anchors)
    flag = np.zeros(z, bool)
    flag[anchors] = True
    aid = {int(a): k for k, a in enumerate(anchors.tolist())}
    seen = np.zeros(z, bool)
    follower = np.full(K, -1)
    seg_bytes = np.zeros(K, np.int64)
    steps = 0
    revisit = False
    for k, a in enumerate(anchors.tolist()):
        i = a
        while True:
            if seen[i]:
                revisit = True
                break
            seen[i] = True
            steps += 1
            seg_bytes[k] += rl[i]
            i = int(succ[i])
            if flag[i]:
                follower[k] = aid[i]
                break
    root = aid[r0]
    chain = [root]
    while follower[chain[-1]] not in (root, -1) and follower[chain[-1]] not in chain:
        chain.append(int(follower[chain[-1]]))
    one_cycle = len(chain) == K and follower[chain[-1]] == root
    accepted = (not revisit) and one_cycle and steps == z and int(seg_bytes.sum()) == n
    root_bytes = int(seg_bytes[chain].sum()) if follower[chain[-1]] == root else -1
    return accepted, z, len(lens), root_bytes, lens[cyc[p]]


def craft(L, rng, swaps):
    L = L.copy()
    n = len(L)
    for _ in range(swaps):
        while True:
            i, j = rng.integers(0, n, 2)
            if L[i] != L[j]:
                break
        L[i], L[j] = L[j], L[i]
    return L


def main():
    rng = np.random.default_rng(20261224)
    stats = dict(trials=0, multi=0, d0_ok=0, d0_modes={}, ds_accept_multi=0, ds_accept_single=0, single=0,
                 ds_rootbytes_eq_cycle=0, ds_rootclosed=0)
    # synthetic small texts and periodic texts
    texts = []
    for _ in range(150):
        n = int(rng.integers(50, 2000))
        sig = int(rng.integers(2, 6))
        texts.append(rng.integers(97, 97 + sig, n).astype(np.uint8))
    for _ in range(60):
        u = rng.integers(97, 100, int(rng.integers(1, 30))).astype(np.uint8)
        texts.append(np.tile(u, int(rng.integers(2, 40))))
    # real L prefix-blocks are not BWTs of their prefixes, so use a real block's full L with crafted swaps
    b = B.load(244)
    real = [("real244", b.L, b.p)]
    cases = []
    for T in texts:
        n = len(T)
        Tb = bytes(T) * 2
        rot = sorted(range(n), key=lambda i: (Tb[i:i + n], i))
        Lr = np.array([T[(i - 1) % n] for i in rot], np.uint8)
        p = rot.index(0)
        cases.append(("syn", Lr, p))
        if len(np.unique(Lr)) < 2:
            continue
        for sw in (1, 2, 3):
            cases.append(("craft%d" % sw, craft(Lr, rng, sw), p))
    for nm, Lr, p in real:
        cases.append((nm, Lr, p))
        for sw in (1, 2):
            cases.append((nm + "craft%d" % sw, craft(Lr, rng, sw), p))
    for nm, Lr, p in cases:
        n = len(Lr)
        ref = reference(Lr, p, n)
        _, lens = cycles(psi_of(Lr))
        multi = len(lens) > 1
        stats["trials"] += 1
        stats["multi"] += int(multi)
        stats["single"] += int(not multi)
        K = 16 if n > 200 else 4
        anchors = rng.choice(n, size=min(K, n), replace=False)
        mode, out = d0(Lr, p, anchors)
        stats["d0_modes"][mode] = stats["d0_modes"].get(mode, 0) + 1
        if mode == "walk" or np.array_equal(out, ref):
            stats["d0_ok"] += 1
        else:
            print("D0 MISMATCH", nm, n, lens[:5], mode)
        acc, zb, ncyc, rootb, pc = dstitch_exact_links(Lr, p, 96 if n > 5000 else 8, rng)
        if acc and multi:
            stats["ds_accept_multi"] += 1
            print("D-STITCH ACCEPTED A MULTI-CYCLE PSI", nm, n, lens[:5])
        if acc and not multi:
            stats["ds_accept_single"] += 1
        if rootb >= 0:
            stats["ds_rootclosed"] += 1
            stats["ds_rootbytes_eq_cycle"] += int(rootb == pc)
    print(stats)


if __name__ == "__main__":
    main()
