"""E2: Lyndon/necklace structure of the captured texts (ANALYSIS ONLY: uses the oracle T).

(a) Duval factorisation of the linear block text T (T = l_1 >= l_2 >= ... >= l_k): k, lengths, repeated
    factors.  The bijective BWT of T is the eBWT of {l_1..l_k}; repeated factors would be the only
    necklace multiplicities a BBWT-style split of this block could expose.
(b) The cyclic BWT (bzip2) sees one necklace: T primitive (single psi-cycle) -> exactly one Lyndon
    conjugate.  Reported: its rotation offset and whether T's necklace has any nontrivial period.
"""
import sys
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B


def duval(s):
    n = len(s)
    i = 0
    out = []
    while i < n:
        j, k = i + 1, i
        while j < n and s[k] <= s[j]:
            k = i if s[k] < s[j] else k + 1
            j += 1
        while i <= k:
            out.append((i, j - k))
            i += j - k
    return out


def main(ids):
    print("id\tn\tk_factors\tdistinct\tlongest\tshortest\trepeated_factor_bytes\tlyndon_rot_offset(p-row isa)\tlens_head")
    for i in ids:
        b = B.load(i)
        s = b.T.tobytes()
        fac = duval(s)
        words = [s[a:a + l] for a, l in fac]
        seen = {}
        rep = 0
        for w in words:
            if w in seen:
                rep += len(w)
            seen[w] = seen.get(w, 0) + 1
        lens = [l for _, l in fac]
        # Lyndon conjugate of the cyclic word = rotation at the row 0 of the BWT matrix (smallest rotation)
        off = int(b.sa[0])
        print(f"{i}\t{b.n}\t{len(fac)}\t{len(seen)}\t{max(lens)}\t{min(lens)}\t{rep}\t{off}\t{lens[:8]}", flush=True)


if __name__ == '__main__':
    main([int(x) for x in sys.argv[1:]])
