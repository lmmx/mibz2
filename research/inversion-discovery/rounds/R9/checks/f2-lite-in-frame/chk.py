"""Independent check of R9 f2-lite-in-frame. Own implementation (does not import the candidate's code).
(1) twins via direct T byte comparison (not lcp); (2) text-order CER D=1 skipped/m; (3) list-schedule makespan vs
work (does skipping shorten Open's lane makespan?); (4) LZ77>=64 readiness under the 96-anchor split.
Oracles sa/T used for counting only.  Usage: python3 chk.py THETA ID ..."""
import sys, json, os, heapq
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B
ROOT = '/home/user/mibz2/research/inversion-discovery'

def setup(b):
    keep = b.open_retained()
    rows = np.flatnonzero(keep)                 # D-rank -> row
    t = b.sa[rows].astype(np.int64)            # time of D-rank
    order = np.argsort(t, kind='stable')        # tour idx -> D-rank
    m = len(rows)
    ts = t[order]
    wl_tour = np.diff(np.append(ts, ts[0] + b.n))  # word length of each visit
    wl = np.empty(m, np.int64); wl[order] = wl_tour
    nx = np.empty(m, np.int64); nx[order] = np.roll(order, -1)
    return rows, t, order, wl, nx, m

def twins_T(b, t, wl, nx, m):
    cand = (nx[1:] == nx[:-1] + 1) & (wl[1:] == wl[:-1])
    idx = np.flatnonzero(cand)
    T = b.T; n = b.n
    ok = np.zeros(len(idx), bool)
    # compare words byte by byte, vectorised by length buckets
    L = wl[idx]
    for k in range(len(idx)):
        pass
    maxl = int(L.max()) if len(L) else 0
    alive = np.ones(len(idx), bool)
    a0 = t[idx]; a1 = t[idx + 1]
    for j in range(min(maxl, 64)):
        act = alive & (L > j)
        if not act.any(): break
        eq = T[(a0[act] + j) % n] == T[(a1[act] + j) % n]
        sub = np.flatnonzero(act); alive[sub[~eq]] = False
    for k in np.flatnonzero(alive & (L > 64)):
        l = int(L[k]); x = (a0[k] + np.arange(l)) % n; y = (a1[k] + np.arange(l)) % n
        alive[k] = np.array_equal(T[x], T[y])
    tw = np.zeros(m, bool); tw[idx[alive]] = True
    return tw

def cer_text(order, tw, theta, m):
    reg = {}   # partner start D-rank -> (h, resume D-rank, reg tour idx)
    walked = 0; skipped = 0; copies = 0; regs = 0; bad = 0
    run = {+1: None, -1: None}   # side -> [start partner, h]
    def close(side, resume, i):
        nonlocal regs
        r = run[side]
        if r is not None and r[1] >= theta:
            regs += 1
            old = reg.get(r[0])
            if old is None or old[0] < r[1]:
                reg[r[0]] = (r[1], resume, i)
        run[side] = None
    pos = np.empty(m, np.int64); pos[order] = np.arange(m)
    i = 0
    while i < m:
        a = int(order[i])
        rec = reg.get(a)
        if rec is not None and rec[2] < i:
            for s in (+1, -1): close(s, a + s, i)
            h = min(rec[0], m - i)
            # verify translation: target's next row after h steps is the recorded resume
            if i + h < m and int(order[i + h]) != rec[1]: bad += 1
            copies += 1; skipped += h; i += h; continue
        walked += 1
        for s in (+1, -1):
            pair = tw[a] if s == 1 else (tw[a - 1] if a >= 1 else False)
            if s == 1 and a + 1 >= m: pair = False
            if pair:
                if run[s] is None: run[s] = [a + s, 1]
                else: run[s][1] += 1
            else:
                close(s, a + s, i)
        i += 1
    return dict(walked=walked, skipped=skipped, copies=copies, regs=regs, bad_resume=bad)

def readiness(b, order, t, m):
    root = int(np.searchsorted(np.flatnonzero(b.open_retained()), b.p))
    bits = int(np.ceil(np.log2(max(m, 2)))); lanes = 12 if bits in (17, 18) else 8
    pos = np.empty(m, np.int64); pos[order] = np.arange(m)
    anc = sorted(set(int(pos[(root + i * m // 96) % m]) for i in range(96)))
    # segments in anchor index order (index i), each runs to the next anchor in tour order
    apos = [int(pos[(root + i * m // 96) % m]) for i in range(96)]
    srt = sorted(apos)
    nxt = {srt[k]: srt[(k + 1) % len(srt)] for k in range(len(srt))}
    seglen = [((nxt[a] - a) % m) or m for a in apos]
    heap = [(0, l) for l in range(lanes)]; tick = np.empty(m, np.int64)
    for i, a in enumerate(apos):
        t0, l = heapq.heappop(heap)
        idx = (a + np.arange(seglen[i])) % m
        tick[idx] = t0 + np.arange(seglen[i])
        heapq.heappush(heap, (t0 + seglen[i], l))
    makespan = max(x for x, _ in heap)
    z = np.load(f"{ROOT}/rounds/R1/checks/oracle-price-list/out/lz77_b{b.id:03d}.npz")
    st, ln, sr = z['st'], z['ln'], z['sr']
    sel = (ln >= 64)
    S, Ln, Q = st[sel], ln[sel], sr[sel]
    ts = t[order]
    dv = np.searchsorted(ts, S, side='right') - 1
    qa = np.searchsorted(ts, Q, side='right') - 1
    qb = np.searchsorted(ts, Q + Ln, side='left') - 1
    ready = 0
    for k in range(len(S)):
        if tick[qa[k]:qb[k] + 1].max() < tick[dv[k]]: ready += 1
    return dict(lanes=lanes, makespan=int(makespan), ideal=-(-m // lanes), z64=int(len(S)), ready=ready,
                seglen_max=int(max(seglen)))

if __name__ == '__main__':
  theta = int(sys.argv[1])
  for bid in map(int, sys.argv[2:]):
      b = B.load(bid)
      rows, t, order, wl, nx, m = setup(b)
      tw = twins_T(b, t, wl, nx, m)
      out = dict(id=bid, m=m, twins=int(tw.sum()), theta=theta)
      out.update(cer_text(order, tw, theta, m))
      out.update(readiness(b, order, t, m))
      print(json.dumps(out), flush=True)
