"""Measure exact distinct-word multiplicity per L-run and per-byte/per-run sharing
on x1 TRAIN blocks (ord 0, 10, ..., 110).

For every row i in [0, n), we know (analysis oracle T/sa):
  - which L-run rid[i] contains i
  - which distinct return word wid contains i (the word spanning the X-return interval containing i)
Counting distinct wids per L-run directly tests whether run-level work can beat D (distinct words)
or Lambda (dictionary bytes).
"""
from __future__ import annotations

import json
import sys
from collections import Counter

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/tools")  # reconcile copy: only this path patched
import blocks as B  # noqa: E402


def measure_block(bid: int, sset: str = "x1", sep: int = ord(",")) -> dict:
    b = B.load(bid, sset)
    n, p, L, T = b.n, b.p, b.L, b.T
    st, ln, by = b.runs()
    nr = len(st)
    rid = np.repeat(np.arange(nr, dtype=np.int32), ln)
    sa = np.asarray(b.sa, np.int64)

    X = (L == sep)
    X[p] = True
    xrows = np.flatnonzero(X)
    times = sa[xrows]
    order = np.argsort(times, kind="stable")
    tour_t = times[order]
    wlen = np.diff(np.append(tour_t, n))
    T_bytes = T.tobytes()

    # Map each text position t to its word ID
    wid_map: dict[bytes, int] = {}
    t_to_wid = np.empty(n, np.int32)
    for k in range(len(tour_t)):
        t0 = int(tour_t[k])
        wl = int(wlen[k])
        w = T_bytes[t0:t0 + wl]
        wid = wid_map.get(w)
        if wid is None:
            wid = len(wid_map)
            wid_map[w] = wid
        t_to_wid[t0:t0 + wl] = wid

    # Row -> word ID via sa (row i has text offset sa[i])
    row_wid = t_to_wid[sa]
    # Note: word ending at row i uses L[i], so shift? Using row_wid[i] assigns each row to the word starting after i
    # Either way, count distinct (rid, wid) pairs and distinct wids per L-run!
    # Also compute exact (rid[i] -> set of wids) via sorted unique (rid, wid)
    keys = (rid.astype(np.int64) << 32) | row_wid.astype(np.int64)
    uniq_pairs = np.unique(keys)
    pair_rids = (uniq_pairs >> 32).astype(np.int32)
    wids_per_run = np.bincount(pair_rids, minlength=nr)
    # Count exact occurrences of each run inside distinct words (for each distinct word, its sequence of visited runs)
    # Run-level degree-1 sharing across distinct words:
    runs_in_1_word = int((wids_per_run == 1).sum())
    runs_in_2_words = int((wids_per_run == 2).sum())
    runs_in_3_4 = int(((wids_per_run >= 3) & (wids_per_run <= 4)).sum())
    runs_in_5p = int((wids_per_run >= 5).sum())

    # Compare against W1's prefix-trie node bound and Lambda
    lam = sum(len(w) for w in wid_map)
    return {
        "ord": bid,
        "n": n,
        "r": nr,
        "D": len(wid_map),
        "Lambda": lam,
        "uniq_run_word_pairs": int(len(uniq_pairs)),
        "pairs_over_r": round(len(uniq_pairs) / nr, 4),
        "runs_1word": runs_in_1_word,
        "runs_2word": runs_in_2_words,
        "runs_3_4word": runs_in_3_4,
        "runs_5pword": runs_in_5p,
        "max_words_per_run": int(wids_per_run.max()),
        "mean_words_per_run": round(float(wids_per_run.mean()), 3),
    }


def main():
    ids = [int(x) for x in sys.argv[1:]]
    rows = []
    for bid in ids:
        assert bid < 117
        res = measure_block(bid)
        rows.append(res)
        print(json.dumps(res))
    nr = sum(r["r"] for r in rows)
    pairs = sum(r["uniq_run_word_pairs"] for r in rows)
    r1 = sum(r["runs_1word"] for r in rows)
    r2 = sum(r["runs_2word"] for r in rows)
    r34 = sum(r["runs_3_4word"] for r in rows)
    r5p = sum(r["runs_5pword"] for r in rows)
    lam = sum(r["Lambda"] for r in rows)
    print(
        f"POOLED ({len(rows)} blks): r={nr:,} Lambda={lam:,} ({lam/nr:.3f} r) "
        f"pairs={pairs:,} ({pairs/nr:.3f} r) | "
        f"1w={r1/nr:.3f} 2w={r2/nr:.3f} 3-4w={r34/nr:.3f} 5+w={r5p/nr:.3f}"
    )


if __name__ == "__main__":
    main()
