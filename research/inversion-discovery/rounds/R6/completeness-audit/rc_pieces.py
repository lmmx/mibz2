#!/usr/bin/env python3
"""R6 completeness-audit: work of 'recompression on runs' (ANALYSIS ONLY; oracles T, sa used for counting).

Round k of Jez recompression (same partition rule and seed as grammar_sizes.py seed 0) keeps the text positions
that start a symbol. Kept rows, in BWT (row) order, carry the induced first-return map psi_k (return time <= 2 per
round). A constructor that performs recompression on the run representation must at least touch every piece of
psi_k in every round. pieces_k = maximal runs of consecutive kept rows mapped to consecutive kept rows.
touched_k = pieces holding a row that leaves or a row whose successor leaves; composed_k = pieces holding a kept row
whose successor leaves (psi_{k+1} = psi_k o psi_k there: a composition must happen; lazy deletion cannot avoid it).
Reports per round: length n_k, pieces_k, cumulative rules; and sum_k pieces_k up to the round where n_k <= m, r, z.
Usage: rc_pieces.py ID ... > rc_pieces.jsonl
"""
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402


def pieces_of(startpos, isa, removed=None):
    """pieces of psi_k; with `removed` (bool per symbol, text order: symbol leaves in this round's rewrite), also the
    number of pieces touched: containing a removed row or a row whose successor is removed"""
    rows = isa[startpos]
    nk = len(rows)
    rank = np.empty(nk, np.int64)
    o = np.argsort(rows, kind="stable")
    rank[o] = np.arange(nk)
    nxt = np.roll(rank, -1)          # cyclic successor in text order
    f = np.empty(nk, np.int64)
    f[rank] = nxt                    # psi_k in rank space
    brk = np.ones(nk, bool)
    brk[1:] = f[1:] != f[:-1] + 1
    P = int(brk.sum())
    if removed is None:
        return P, None
    pid = np.cumsum(brk) - 1         # piece id per rank
    rem_rank = np.zeros(nk, bool)
    rem_rank[rank] = removed
    touched = rem_rank | rem_rank[f]
    img = rem_rank[f] & ~rem_rank       # kept row whose successor leaves: psi_{k+1} composes psi_k here
    return P, (int(len(np.unique(pid[touched]))), int(len(np.unique(pid[img]))))


def run(T, isa, seed=0, K=4):
    """traj entries: (round, n_k after round, pieces of psi_k before round, touched pieces of psi_k, rules after round,
    composed pieces of psi_k = pieces holding a kept row whose successor leaves)"""
    rng = np.random.default_rng(seed)
    s = T.astype(np.int64)
    sp = np.arange(len(s), dtype=np.int64)
    nxt = 256
    rules = 0
    traj = []
    rnd = 0
    while len(s) > 1:
        rnd += 1
        s_in, sp_in = s, sp
        h = np.ones(len(s), bool)
        h[1:] = s[1:] != s[:-1]
        st = np.flatnonzero(h)
        ln = np.diff(np.append(st, len(s)))
        gone = ~h.copy()                 # block members after the first leave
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
            sp = sp[st]
        if len(s) > 1:
            best = None
            for _ in range(K):
                side = rng.integers(0, 2, size=nxt, dtype=np.int8)
                a, b = side[s[:-1]], side[s[1:]]
                for d in (0, 1):
                    isp = (a == d) & (b == 1 - d)
                    c = int(isp.sum())
                    if best is None or c > best[0]:
                        best = (c, isp)
            pos = np.flatnonzero(best[1])
            if len(pos):
                keys = s[pos] * nxt + s[pos + 1]
                u, inv = np.unique(keys, return_inverse=True)
                rules += len(u)
                s2 = s.copy()
                s2[pos] = nxt + inv
                nxt += len(u)
                keep = np.ones(len(s), bool)
                keep[pos + 1] = False
                # map pair seconds back to the round's input symbols
                gone[st[pos + 1]] = True
                s = s2[keep]
                sp = sp[keep]
        P, (A, C) = pieces_of(sp_in, isa, gone)
        traj.append((rnd, int(len(s)), P, A, int(rules), C))
    return traj


for i in map(int, sys.argv[1:]):
    b = B.load(i)
    st, _, _ = b.runs()
    r = len(st)
    m = int(b.open_retained().sum())
    tr = run(b.T, b.isa())
    out = dict(id=i, n=b.n, r=r, m=m, traj=tr)
    for lab, tgt in (("m", m), ("r", r)):
        k = next(j for j, t in enumerate(tr) if t[1] <= tgt)       # first round whose output length <= tgt
        out[f"round_to_{lab}"] = tr[k][0]
        out[f"sum_pieces_to_{lab}"] = int(sum(t[2] for t in tr[:k + 1]))
        out[f"sum_touched_to_{lab}"] = int(sum(t[3] for t in tr[:k + 1]))
        out[f"sum_composed_to_{lab}"] = int(sum(t[5] for t in tr[:k + 1]))
    out["sum_pieces_all"] = int(sum(t[2] for t in tr))
    out["sum_touched_all"] = int(sum(t[3] for t in tr))
    out["sum_composed_all"] = int(sum(t[5] for t in tr))
    print(json.dumps(out), flush=True)
