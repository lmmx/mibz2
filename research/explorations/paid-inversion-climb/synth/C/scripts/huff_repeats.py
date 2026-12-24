#!/usr/bin/env python3
"""huff_repeats.py: does a memoised decode of repeated compressed bit strings have anything to hit?

A decode cache keyed on (table, next k bits) is exact (a prefix code's parse of an equal bit string from a
codeword boundary is equal), so its ceiling is the share of symbols inside repeats. With the same table and
the same symbols the bits are equal, so symbol repeats bound bit repeats from above. Two counts per block:
  - whole 50-symbol groups equal to an earlier group of the block (ignoring tables: an upper bound);
  - symbols covered by a greedy LZ parse of the symbol sequence with matches of at least 16 symbols.

    python3 huff_repeats.py
"""
import pathlib
import sys

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "captures"))
from load import blocks, load  # noqa: E402


def main():
    tot = {"x1": [0, 0, 0, 0], "dev": [0, 0, 0, 0]}
    for b in blocks():
        s = np.asarray(load(b).syms, dtype=np.int64)
        n, ng = len(s), len(s) // 50
        seen, rep = set(), 0
        for g in range(ng):
            t = s[g * 50:(g + 1) * 50].tobytes()
            rep += t in seen
            seen.add(t)
        k, h, i, cov = 16, {}, 0, 0
        while i + k <= n:
            key = s[i:i + k].tobytes()
            if key in h:
                j, ln = h[key], k
                while i + ln < n and j + ln < i and s[j + ln] == s[i + ln]:
                    ln += 1
                cov += ln
                for q in range(i, min(i + ln, n - k + 1), 4):
                    h.setdefault(s[q:q + k].tobytes(), q)
                i += ln
            else:
                h[key] = i
                i += 1
        print(f"{b[0]}-b{b[1]}: groups {ng} repeated {rep} ({rep/ng:.4f}); symbols in >=16-symbol repeats "
              f"{cov} ({cov/n:.4f})")
        t = tot[b[0]]
        t[0] += ng; t[1] += rep; t[2] += n; t[3] += cov
    for tag, t in tot.items():
        print(f"POOL {tag}: repeated groups {t[1]/t[0]:.4f}; repeat-covered symbols {t[3]/t[2]:.4f}")


if __name__ == "__main__":
    main()
