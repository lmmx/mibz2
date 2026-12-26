"""Reconciler's E0 probe of the checkpoint's 'singleton-word' clue (TRAIN only). Using the checkpoint census's exact
forward-cell decomposition (same cell rule: adjacent row, same prefix id, same destination run, same next-in-X, consecutive
origin), split forward events E_fwd by whether the cell's trie node (prefix) holds exactly one row (a unique prefix:
the tail of a singleton word, which a 'prune singletons' walk would not explore) or >= 2 rows.
usage: UC_DATA=... python3 -I singleton_events.py BID..."""
import os, sys, pathlib
import numpy as np
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / "scripts"))
from census_structure import load_block, compute_runs, compute_psi_lf  # noqa: E402

def main():
    tot = dict(r=0, E=0, E1=0, rows1=0, n=0)
    for bid in map(int, sys.argv[1:]):
        assert bid < 117
        n, p, crc, L, T, sa = load_block(bid)
        psi, lf = compute_psi_lf(L)
        st, ln, by = compute_runs(L); r = len(st)
        rid = np.repeat(np.arange(r), ln)
        X = (L == ord(",")); X[p] = True
        xr = np.flatnonzero(X); V = len(xr)
        rank_X = np.full(n, -1, np.int64); rank_X[xr] = np.arange(V)
        t_X = sa[xr]; o = np.argsort(t_X, kind="stable"); tour_t = t_X[o]; tour_ranks = rank_X[xr[o]]
        idx = np.searchsorted(tour_t, sa, side="right") - 1
        origin_rank = tour_ranks[idx]
        F = L[psi]
        cur_rows = xr.copy(); cur_pref = np.zeros(V, np.int64)
        E = E1 = rows1 = 0
        while len(cur_rows):
            dst = psi[cur_rows]; dst_rid = rid[dst]; dst_X = X[dst]
            adj = cur_rows[1:] == cur_rows[:-1] + 1
            brk = ~(adj & (cur_pref[1:] == cur_pref[:-1]) & (dst_rid[1:] == dst_rid[:-1]) & (dst_X[1:] == dst_X[:-1])
                    & (origin_rank[cur_rows][1:] == origin_rank[cur_rows][:-1] + 1))
            starts = np.concatenate(([0], np.flatnonzero(brk) + 1))
            cnt = np.bincount(cur_pref)                      # rows per trie node at this depth
            single = cnt[cur_pref] == 1                      # row's node holds one row (unique prefix)
            E += len(starts); E1 += int(single[starts].sum()); rows1 += int(single.sum())
            cont = ~dst_X
            if not cont.any(): break
            keys = (cur_pref[cont] << 8) | F[cur_rows[cont]]
            nr = dst[cont]; oo = np.argsort(nr, kind="stable")
            _, inv = np.unique(keys[oo], return_inverse=True)
            cur_rows = nr[oo]; cur_pref = inv
        print(f"b{bid:03d} r={r} E_fwd={E} ({E/r:.4f} r)  events in one-row trie nodes={E1} ({E1/r:.4f} r, {E1/E:.1%})  rows in one-row nodes={rows1} ({rows1/n:.1%} of n)")
        for k, v in (("r", r), ("E", E), ("E1", E1), ("rows1", rows1), ("n", n)): tot[k] += v
    print(f"POOLED: E_fwd/r {tot['E']/tot['r']:.4f}; one-row-node events {tot['E1']/tot['r']:.4f} r ({tot['E1']/tot['E']:.1%}); "
          f"multi-row-node events {(tot['E']-tot['E1'])/tot['r']:.4f} r; rows in one-row nodes {tot['rows1']/tot['n']:.1%} of n")

if __name__ == "__main__":
    main()
