#!/usr/bin/env python3
"""R6 completeness-audit: sizes of two grammar classes that the R4 F3 closure did not count (ANALYSIS ONLY).

Per block (fresh ids, fit + held-out):
  r, n, m        maximal L runs, length, Open retained rows (LIMIT 16 + p)
  z              greedy self-referential LZ77 of the linear text (map/census-text/ct.py lpf + greedy; exact)
  CDAWG          maximal repeats of the cyclic text = LCP intervals (rotation trie internal nodes, root included)
                 whose L column is not constant (left-maximal); e = sum of their child counts (right extensions,
                 leaf children included) = CDAWG edges; nodes = number of maximal repeats.  All-interval edge count
                 (suffix-tree edges) is reported as a sanity value (~ 2n).
  recompression  Jez recompression of the linear text T (block compression a^k -> one rule per distinct (a, k);
                 pair compression with a symbol partition chosen per round as the best of K random bit
                 assignments, both directions; one rule per distinct pair).  g_rc = total rules (an RLSLP).
                 'traj' = (round, length, cumulative rules) after each round, for the partial-recompression check.
ORACLES: lcp, sa, T are used for counting only; nothing here is a decoder.
Usage: grammar_sizes.py ID ... > grammar_sizes.jsonl
"""
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/map/census-text")
import blocks as B  # noqa: E402
import ct  # noqa: E402


def cdawg_counts(L, lcp):
    n = len(L)
    a = lcp.astype(np.int64)
    a[0] = 0
    lv = ct.sparse_table(a)
    psv, nsv = ct.psv_nsv(a, lv)
    del lv
    k = np.arange(1, n, dtype=np.int64)
    ell = a[1:]
    lb = np.maximum(psv[1:], 0)
    rb = np.where(nsv[1:] >= 0, nsv[1:] - 1, n - 1)
    key = ell * (n + 1) + lb
    o = np.argsort(key, kind="stable")
    ks = key[o]
    first = np.ones(len(ks), bool)
    first[1:] = ks[1:] != ks[:-1]
    fi = np.flatnonzero(first)
    cnt = np.diff(np.append(fi, len(ks)))
    I_lb = lb[o][fi]
    I_rb = rb[o][fi]
    child = cnt + 1
    head = np.zeros(n, np.int64)
    head[1:] = (L[1:] != L[:-1]).astype(np.int64)
    rbc = np.cumsum(head)
    leftmax = (rbc[I_rb] - rbc[I_lb]) > 0
    return dict(intervals=int(len(fi)), st_edges=int(child.sum()), mr_nodes=int(leftmax.sum()),
                e=int(child[leftmax].sum()), max_lcp=int(a.max()))


def recompress(T, seed, K=4):
    rng = np.random.default_rng(seed)
    s = T.astype(np.int64)
    nxt = 256
    rules = 0
    traj = []
    rnd = 0
    while len(s) > 1:
        # block compression
        h = np.ones(len(s), bool)
        h[1:] = s[1:] != s[:-1]
        st = np.flatnonzero(h)
        ln = np.diff(np.append(st, len(s)))
        if (ln > 1).any():
            sym = s[st]
            mk = ln > 1
            keys = sym[mk] * (1 << 21) + ln[mk]
            u, inv = np.unique(keys, return_inverse=True)
            rules += len(u)
            sym = sym.copy()
            sym[mk] = nxt + inv
            nxt += len(u)
            s = sym
        if len(s) <= 1:
            traj.append((rnd, int(len(s)), int(rules)))
            break
        # pair compression: best of K random partitions, both directions
        best = None
        for _ in range(K):
            side = rng.integers(0, 2, size=nxt, dtype=np.int8)
            a, b = side[s[:-1]], side[s[1:]]
            for d in (0, 1):
                isp = (a == d) & (b == 1 - d)
                c = int(isp.sum())
                if best is None or c > best[0]:
                    best = (c, isp)
        isp = best[1]
        pos = np.flatnonzero(isp)
        if len(pos):
            keys = s[pos] * nxt + s[pos + 1]
            u, inv = np.unique(keys, return_inverse=True)
            rules += len(u)
            s2 = s.copy()
            s2[pos] = nxt + inv
            nxt += len(u)
            keep = np.ones(len(s), bool)
            keep[pos + 1] = False
            s = s2[keep]
        rnd += 1
        traj.append((rnd, int(len(s)), int(rules)))
    return rules, rnd, traj


def main():
    for i in map(int, sys.argv[1:]):
        t0 = time.time()
        b = B.load(i)
        n = b.n
        st, ln, _ = b.runs()
        r = len(st)
        m = int(b.open_retained().sum())
        out = dict(id=i, n=n, r=r, m=m)
        if int(b.lcp.max()) >= n:
            out["periodic"] = True
            print(json.dumps(out), flush=True)
            continue
        LPF, _, _ = ct.lpf(b.sa, b.lcp)
        zs, _ = ct.greedy(LPF)
        out["z"] = int(len(zs))
        del LPF
        out.update(cdawg_counts(b.L, b.lcp))
        res = []
        for seed in (0, 1, 2):
            g, rounds, traj = recompress(b.T, seed)
            res.append((g, rounds, traj))
        gs = [x[0] for x in res]
        out["g_rc_seeds"] = gs
        out["g_rc_min"] = int(min(gs))
        out["rc_rounds"] = [x[1] for x in res]
        out["rc_traj0"] = res[0][2]
        out["sec"] = round(time.time() - t0, 1)
        print(json.dumps(out), flush=True)


if __name__ == "__main__":
    main()
