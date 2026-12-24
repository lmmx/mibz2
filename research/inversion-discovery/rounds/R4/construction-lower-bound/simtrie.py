#!/usr/bin/env python3
"""R4 construction-lower-bound: forward-simulation trie keyed on STRIP sequences only (ANALYSIS ONLY).

clb.py's T_psi keyed each walk's root on (R-block, first strip) and required row adjacency, which forbids
sharing between bands whose start rows lie in different R-blocks but whose walks enter the same strip.
Here the key of a walk from R row r is (top[psi r], top[psi^2 r], ...) up to the last strip (the band's strip
sequence), the class a simulation with prefix sharing can exploit. Because R rows with equal first strip are
contiguous among R rows in row order and every step is order preserving within a piece, the trie equals
row-order consecutive-LCP sharing (principal P10's 'row-order prefix reuse'): both are computed and compared.
Outputs per block: P8 steps (sum strips crossed), trie step nodes, consecutive-LCP own steps, bands, rate.
Usage: simtrie.py ID ..."""
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402


def analyse(i):
    T0 = time.time()
    b = B.load(i)
    n = b.n
    st, ln, by = b.runs()
    r = len(st)
    R = b.open_retained()
    thick = ~R
    psi = b.psi()
    runidx = np.repeat(np.arange(r, dtype=np.int64), ln)
    cb = np.zeros(n, bool)
    cb[0] = True
    cb[1:] = (R[1:] != R[:-1]) | (thick[1:] & thick[:-1] & (runidx[1:] != runidx[:-1]))
    cstart = np.flatnonzero(cb).astype(np.int64)
    ncomp = len(cstart)
    top = np.repeat(np.arange(ncomp, dtype=np.int64), np.diff(np.append(cstart, n)))
    inJ = R[psi]
    # walks start at R rows not in J (non-empty bands); keep row order
    Rpos = np.flatnonzero(R & ~inJ).astype(np.int64)
    cur = psi[Rpos]                    # first strip row of each band
    # trie by run flags: flag[k] = walk k shares the current node with walk k-1
    flag = np.zeros(len(cur), bool)
    flag[1:] = top[cur[1:]] == top[cur[:-1]]
    idx = np.arange(len(cur))
    trie = 0
    p8 = 0
    lens = np.zeros(len(cur), np.int64)    # strips crossed per band
    lcp = np.zeros(len(cur), np.int64)     # LCP with row-order predecessor (in strips)
    alive_pair = np.zeros(len(cur), bool)  # predecessor still agreeing
    alive_pair[1:] = flag[1:]
    lvl = 0
    while len(idx):
        lvl += 1
        trie += int((~flag).sum())
        lens[idx] += 1
        lcp[idx[flag]] += 1
        # advance: a walk continues while the current strip row is not in J
        go = ~inJ[cur]
        if not go.any():
            break
        cur2 = psi[cur]
        fn = flag.copy()
        fn[1:] &= go[:-1] & go[1:] & (top[cur2[1:]] == top[cur2[:-1]])
        fn[0] = False
        idx, cur, flag = idx[go], cur2[go], fn[go]
    p8 = int(lens.sum())
    own = int((lens - lcp).sum())
    bands = len(Rpos)
    return dict(id=i, bands_nonempty=bands, P8_steps=p8, trie_strip_nodes=trie, rowlcp_own_steps=own,
                trie_eq_rowlcp=trie == own, trie_over_P8=round(trie / p8, 4), levels=lvl, secs=round(time.time() - T0, 1))


if __name__ == "__main__":
    for a in sys.argv[1:]:
        print(json.dumps(analyse(int(a))), flush=True)
