"""Checker: does the candidate's 'free self-check' (sum of t over parts landing in strip pieces == n - m iff no
R-free cycle) hold for the specified record kernel?  Sums t over kernel events whose piece q is a strip piece,
with and without weighting by the number of strip pieces in q's precomposed rigid chain.  usage: selfcheck.py ID..."""
import json, sys
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R3/checks/forward-band-sim")
import blocks as B, ftk

for a in sys.argv[1:]:
    b = B.load(int(a)); n = b.n; L = b.L
    head = np.ones(n, bool); head[1:] = L[1:] != L[:-1]
    st = np.flatnonzero(head); ln = np.diff(np.append(st, n)); ch = L[st]
    pieces = ftk.split_pieces(st.tolist(), ln.tolist(), ch.tolist(), b.p, ftk.LIMIT)
    T = ftk.build(n, pieces)
    # strip pieces in each piece's chain = len(chain) - (1 if chain ends in an R-block else 0)
    nstrip = [len(T.chain[i]) - (1 if T.leaf[i] else 0) for i in range(T.P)]
    plain = weighted = 0
    orig = T.lookup
    pend = T.pend_pad
    for (a0, h0, D0) in T.roots:
        stack = [(a0, h0)]
        while stack:
            z, h = stack.pop()
            while True:
                q = orig(z, "x")
                t = min(h, pend[q] - z)
                if t < h:
                    stack.append((z + t, h - t))
                if T.ptype[q] == 1:
                    plain += t; weighted += t * nstrip[q]
                if T.leaf[q]:
                    break
                z, h = z + T.zadd[q], t
    print(json.dumps(dict(block=int(a), n_minus_m=n - T.m, sum_t_strip_parts=plain, sum_t_weighted_by_chain=weighted,
                          max_pieces_block=T.P)))
