"""R6 identifier-io-bound, part 2: line transfers of the identifier probes under visit orders (ANALYSIS ONLY).

Probes = one table read per identifier visit (the read at row tr[j] that yields tr[j+1]); the cache is given
to the identifier probes ALONE (generous to the decoder: the lower-bound direction). Line = 64 B.

Orders (legal = respects the chain dependency tr[j] -> tr[j+1] inside each identifier streak):
  tour     legal   one lane, tour (time) order
  lanes12  legal   12 lanes, streaks taken in tour order, round-robin one probe per lane (Open-like)
  lockstep legal   every streak advanced together, round j = j-th probe of every live streak, sorted by
                   address inside the round (maximal deferral with the natural frontier W = #streaks)
  sorted   ILLEGAL all probes in address order (dependency-free permutation sweep; = compulsory misses)
  random   ILLEGAL shuffled probes (no-structure reference)
Policies: LRU (hardware-like) and OPT (Belady, the minimum for that order) at C = 512 lines (32 KiB) and
4096 lines (256 KiB).

Usage: python3 idcache.py OUT.jsonl BLOCK [BLOCK ...]    (<= 8 blocks)
"""
from __future__ import annotations

import heapq
import json
import sys
import time
from collections import OrderedDict

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/map/census-text")
import ct  # noqa: E402

A_ID = np.zeros(256, bool)
for ch in b"0123456789abcdefABCDEF$-":
    A_ID[ch] = True
CS = (512, 4096)


def runs_of_true(x):
    d = np.diff(np.concatenate(([0], x.astype(np.int8), [0])))
    s = np.flatnonzero(d == 1)
    e = np.flatnonzero(d == -1)
    return s, e - s


def lru_misses(seq, C):
    """per-access miss flags under LRU with C lines"""
    od = OrderedDict()
    miss = np.zeros(len(seq), bool)
    for k, x in enumerate(seq):
        if x in od:
            od.move_to_end(x)
        else:
            miss[k] = True
            od[x] = None
            if len(od) > C:
                od.popitem(last=False)
    return miss


def opt_misses(seq, C):
    """per-access miss flags under Belady OPT with C lines (offline minimum for this order)"""
    seq = np.asarray(seq, np.int64)
    N = len(seq)
    o = np.argsort(seq, kind="stable")
    nxt = np.full(N, N + 1, np.int64)
    same = seq[o[1:]] == seq[o[:-1]]
    nxt[o[:-1][same]] = o[1:][same]
    seql = seq.tolist()
    nxtl = nxt.tolist()
    cache = {}
    heap = []
    miss = np.zeros(N, bool)
    for i in range(N):
        x = seql[i]
        nu = nxtl[i]
        if x in cache:
            cache[x] = nu
            heapq.heappush(heap, (-nu, x))
            continue
        miss[i] = True
        if len(cache) >= C:
            while True:
                negnu, y = heapq.heappop(heap)
                if cache.get(y) == -negnu:
                    del cache[y]
                    break
        cache[x] = nu
        heapq.heappush(heap, (-nu, x))
    return miss


def orders(ss, ll, addr_of_visit, rng):
    """yield (name, visit-index sequence)"""
    # tour: identifier visits in time order
    tour = np.concatenate([np.arange(a, a + k) for a, k in zip(ss, ll)])
    yield "tour", tour
    # lanes12
    K = 12
    seq = []
    nxt_streak = 0
    lanes = []
    while nxt_streak < len(ss) and len(lanes) < K:
        lanes.append([ss[nxt_streak], ss[nxt_streak] + ll[nxt_streak]])
        nxt_streak += 1
    while lanes:
        alive = []
        for cur in lanes:
            seq.append(cur[0])
            cur[0] += 1
            if cur[0] < cur[1]:
                alive.append(cur)
            elif nxt_streak < len(ss):
                alive.append([ss[nxt_streak], ss[nxt_streak] + ll[nxt_streak]])
                nxt_streak += 1
        lanes = alive
    yield "lanes12", np.array(seq, np.int64)
    # lockstep, sorted by address inside each round
    maxl = int(ll.max())
    parts = []
    for j in range(maxl):
        live = ss[ll > j] + j
        parts.append(live[np.argsort(addr_of_visit(live), kind="stable")])
    yield "lockstep", np.concatenate(parts)
    parts = [ss[ll > j] + j for j in range(maxl)]
    yield "lockstep_unsorted", np.concatenate(parts)
    yield "sorted", tour[np.argsort(addr_of_visit(tour), kind="stable")]
    yield "random", tour[rng.permutation(len(tour))]


def one(i, rng):
    t0 = time.time()
    b = B.load(i)
    n = b.n
    mask = b.open_retained()
    R = np.flatnonzero(mask)
    m = len(R)
    rank_of = np.full(n, -1, np.int64)
    rank_of[R] = np.arange(m)
    tr, tt, tl = b.tour(mask)
    lit = tl == 1
    s_, l_ = runs_of_true(lit)
    keep = l_ >= 32
    ss, ll = s_[keep], l_[keep]
    vis = np.concatenate([np.arange(a, a + k) for a, k in zip(ss, ll)])
    # repeated identifier bytes: LZ77 (>= 8 B phrase, copy-coverable) and the symmetric test below
    LPF, _, _ = ct.lpf(b.sa, b.lcp)
    st, ln = ct.greedy(LPF)
    rep_of_visit = np.zeros(len(tr), bool)
    ph = np.searchsorted(st, tt[vis], side="right") - 1
    lz8 = ln[ph] >= 8
    # symmetric repeat test: the 8 bytes starting at this visit occur elsewhere in the block
    lcp = b.lcp.astype(np.int64)
    x = tr[vis]
    nb = np.maximum(lcp[x], lcp[(x + 1) % n])
    rep_of_visit[vis] = nb >= 8
    I_rows_sorted = np.sort(tr[vis])
    Fbyte_R = b.T[b.sa[R].astype(np.int64)]
    Kmask_R = A_ID[Fbyte_R]
    K_rank_of = np.full(n, -1, np.int64)
    K_rank_of[R[Kmask_R]] = np.arange(int(Kmask_R.sum()))
    tables = {
        "R@4B": (lambda v: rank_of[tr[v]], 4.0),
        "K@3B": (lambda v: np.where(K_rank_of[tr[v]] >= 0, K_rank_of[tr[v]], len(K_rank_of) + rank_of[tr[v]]), 3.0),
        "I@2B": (lambda v: np.searchsorted(I_rows_sorted, tr[v]), 2.0),
        "I@0.5B": (lambda v: np.searchsorted(I_rows_sorted, tr[v]), 0.5),
    }
    out = dict(id=i, NI=int(len(vis)), W=int(len(ss)), rep8=int(rep_of_visit[vis].sum()), lz8=int(lz8.sum()), res={})
    for tname, (coordf, d) in tables.items():
        line_of_visit = lambda v, coordf=coordf, d=d: np.floor(coordf(v) * d / 64).astype(np.int64)  # noqa: E731
        F = int(len(np.unique(line_of_visit(vis))))
        res = dict(F_lines=F)
        for oname, seqv in orders(ss, ll, line_of_visit, rng):
            seq = line_of_visit(seqv)
            rep = rep_of_visit[seqv]
            r = {}
            for C in CS:
                for pol, fn in (("lru", lambda q, C=C: lru_misses(q.tolist(), C)), ("opt", lambda q, C=C: opt_misses(q, C))):
                    mf = fn(seq)
                    r[f"{pol}{C}"] = float(mf.mean())
                    r[f"{pol}{C}_uniq"] = float(mf[~rep].mean())
                    r[f"{pol}{C}_rep"] = float(mf[rep].mean()) if rep.any() else None
            res[oname] = r
        out["res"][tname] = res
    out["secs"] = round(time.time() - t0, 1)
    return out


if __name__ == "__main__":
    dst = sys.argv[1]
    ids = [int(x) for x in sys.argv[2:]]
    assert 1 <= len(ids) <= 8
    rng = np.random.default_rng(7)
    with open(dst, "w") as f:
        for i in ids:
            r = one(i, rng)
            f.write(json.dumps(r) + "\n")
            f.flush()
            print(i, "NI", r["NI"], "secs", r["secs"], file=sys.stderr)
