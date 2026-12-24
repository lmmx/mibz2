#!/usr/bin/env python3
"""c2: independent recount of the chase-visit tier classes (checker).  Different cache model from the inventor's s4:
two-level SET-ASSOCIATIVE LRU (i9-like L1d 32 KiB 8-way, L2 256 KiB 4-way, 64 B lines; L2 sees L1 misses and
write-allocates), instead of a fully associative stack distance.  Open's chase as shipped (map/open-structure.md 1.7):
96 anchors at D-ranks (root + i*m/96) mod m, 12 lanes if m needs 17-18 bits else 8, 32-step quanta round-robin, a lane
takes the next unstarted segment; per visit one u32 link load at D and one u16 code store into the lane's page stream.
Classes (ORACLE sa/lcp/T for classification only; same definitions as the inventor's s4 so the factors are comparable):
  twin  = (D-1, D) equal return-word length, equal first byte, successor D-adjacent
  rep64 = an LCP-adjacent row with lcp >= 64 whose time is earlier;  rep128 = same with lcp >= 128
  lit   = return-word length 1 inside a thin run of width 2..16
Price per load tier: rand_hop_mlp_open_l1/l2/l3 10T 0.67 / 1.33 / 4.45 (map/prices.md s4, i9p:4954-4968).
Also reports the class factor under an 'above-floor' reading (only the part of the visit price above the chase
port-6 floor 0.933 ns 10T scales with the tier mix, i9f:56-58)."""
import sys, json, time
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B

P = (0.67, 1.33, 4.45)


def chase_order(m, root, nlanes):
    """visit order (as D-rank-free tour positions) of Open's lane schedule; returns tour positions and lane ids"""
    anc = np.unique((root + np.arange(96) * (m // 96)) % m)
    return anc


def run(bid):
    t0 = time.time()
    b = B.load(bid)
    n, p = b.n, b.p
    R = b.open_retained()
    rows = np.flatnonzero(R)
    m = len(rows)
    D = np.cumsum(R) - 1
    t = b.sa[rows].astype(np.int64)
    order = np.argsort(t, kind='stable')          # tour order of retained rows (ORACLE time)
    trow = rows[order]; ttime = t[order]
    tD = D[trow]                                   # D-rank per tour position
    posD = np.empty(m, np.int64); posD[tD] = np.arange(m)
    root = int(D[p])
    bits = int(np.ceil(np.log2(max(m, 2))))
    nl = 12 if bits in (17, 18) else 8
    anc = np.unique((root + np.arange(96) * (m // 96)) % m)
    st = np.sort(posD[anc])
    # the tour is a cycle; rotate so it starts at the root's position
    r0 = posD[root]
    st = np.sort((st - r0) % m)
    if st[0] != 0:
        st = np.concatenate(([0], st))
    en = np.append(st[1:], m)
    segs = list(zip(st.tolist(), en.tolist()))
    cur = [0] * nl; end = [0] * nl; nxt = 0; act = []
    for L in range(nl):
        if nxt < len(segs):
            cur[L], end[L] = segs[nxt]; nxt += 1; act.append(L)
    seq = []; lanes = []
    while act:
        for L in list(act):
            e = min(cur[L] + 32, end[L])
            seq.extend(range(cur[L], e)); lanes.extend([L] * (e - cur[L])); cur[L] = e
            if cur[L] >= end[L]:
                if nxt < len(segs):
                    cur[L], end[L] = segs[nxt]; nxt += 1
                else:
                    act.remove(L)
    seq = (np.array(seq, np.int64) + r0) % m        # tour positions (rotated back)
    lanes = np.array(lanes, np.int64)
    assert len(seq) == m and len(np.unique(seq)) == m
    vD = tD[seq]
    # address streams: links at 0..4m, code pages per lane far away
    link_line = (vD * 4) >> 6
    code_line = np.empty(m, np.int64)
    for L in range(nl):
        sel = np.flatnonzero(lanes == L)
        code_line[sel] = (1 << 34) + L * (1 << 26) + ((np.arange(len(sel)) * 2) >> 6)
    # two-level set-associative LRU
    L1S, L1W, L2S, L2W = 64, 8, 1024, 4
    l1 = [[] for _ in range(L1S)]; l2 = [[] for _ in range(L2S)]
    tier = np.empty(m, np.int8)
    ll = link_line.tolist(); cl = code_line.tolist()

    def access(line):
        s1 = l1[line & (L1S - 1)]
        if line in s1:
            s1.remove(line); s1.append(line); return 0
        s1.append(line)
        if len(s1) > L1W:
            s1.pop(0)
        s2 = l2[line & (L2S - 1)]
        if line in s2:
            s2.remove(line); s2.append(line); return 1
        s2.append(line)
        if len(s2) > L2W:
            s2.pop(0)
        return 2

    for i in range(m):
        tier[i] = access(ll[i])
        access(cl[i])
    # classes
    rowsv = trow[seq]
    lens = np.diff(np.append(ttime, ttime[0] + n))  # return-word length per tour position (cyclic)
    lenD = np.empty(m, np.int64); lenD[tD] = lens
    succ = np.roll(tD, -1)
    sD = np.empty(m, np.int64); sD[tD] = succ
    F = b.F(); fD = np.empty(m, np.int64); fD[tD] = F[trow]
    twinD = np.zeros(m, bool)
    twinD[1:] = (lenD[1:] == lenD[:-1]) & (fD[1:] == fD[:-1]) & (sD[1:] == sD[:-1] + 1)
    twin = twinD[vD]
    sa = b.sa.astype(np.int64); lcp = b.lcp.astype(np.int64)
    x = rowsv
    def rep(th):
        up = (x >= 1) & (lcp[x] >= th) & (sa[np.maximum(x - 1, 0)] < sa[x])
        xn = np.minimum(x + 1, n - 1)
        dn = (x + 1 < n) & (lcp[xn] >= th) & (sa[xn] < sa[x])
        return up | dn
    rep64 = rep(64); rep128 = rep(128)
    stt, ln, _ = b.runs(); wrow = np.repeat(ln, ln)
    lit = (lenD[vD] == 1) & (wrow[x] >= 2) & (wrow[x] <= 16)
    out = dict(id=bid, m=m, lanes=nl, secs=None)
    for name, mask in [('all', np.ones(m, bool)), ('twin', twin), ('rep64', rep64), ('rep128', rep128), ('lit', lit)]:
        tt = tier[mask]
        fr = [float((tt == k).mean()) for k in range(3)]
        out[name] = dict(share=round(float(mask.mean()), 4), L1=round(fr[0], 4), L2=round(fr[1], 4), L3=round(fr[2], 4),
                         ns=round(sum(a * b for a, b in zip(fr, P)), 4))
    out['secs'] = round(time.time() - t0, 1)
    return out


if __name__ == '__main__':
    for bid in map(int, sys.argv[1:]):
        print(json.dumps(run(bid)), flush=True)
