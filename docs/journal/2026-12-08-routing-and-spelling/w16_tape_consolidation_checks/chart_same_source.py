"""Measure event alignment at the actual source of k=1 overlays. Requires token_repeats_census.py."""

import sys
from token_repeats_census import build, expand, rle1, cyclic_sa, suffix_order
import numpy as np
from itertools import accumulate
from pathlib import Path
from bisect import bisect_left, bisect_right


def read(path):
    t = rle1(Path(path).read_bytes()[:200000])
    col = np.frombuffer(t, dtype=np.uint8)[(cyclic_sa(t) - 1) % len(t)]
    rules, sizes, root, labels, _ = build(col)
    text = expand([root], labels, rules)
    start = set()
    tape = []
    stack = [root]
    while stack:
        v = stack.pop()
        if v in start or rules[v] is None:
            tape.append(v)
        else:
            a, b = rules[v]
            stack.extend((b, a))
        start.add(v)
    names = []
    ids = {}
    for i, q in enumerate(rules):
        key = labels[i] if q is None else tuple(names[c] for c in q)
        names.append(ids.setdefault(key, len(ids)))
    offsets = [0, *accumulate(sizes[v] for v in tape)]
    return text, tape, [names[v] for v in tape], offsets


def neighbors(text):
    n = len(text)
    sa = suffix_order(list(text))
    ranks = [0] * n
    for i, p in enumerate(sa):
        ranks[p] = i
    lcp = [0] * (n + 1)
    h = 0
    for p, rank in enumerate(ranks):
        if rank == 0:
            h = 0
            continue
        q = sa[rank - 1]
        while p + h < n and q + h < n and text[p + h] == text[q + h]:
            h += 1
        lcp[rank] = h
        h = max(0, h - 1)
    return sa, ranks, lcp


def check(path):
    text, raw, ids, off = read(path)
    sa, ranks, h = neighbors(text)
    n = len(text)
    for L in (8, 16):
        stats = []
        p = 0
        while p < n:
            rank = ranks[p]
            choices = []
            for i, ell in ((rank - 1, h[rank]), (rank + 1, h[rank + 1])):
                if 0 <= i < n and sa[i] < p and ell >= L:
                    choices.append((ell, sa[i]))
            if not choices:
                p += 1
                continue
            length = max(t[0] for t in choices)
            alternatives = []
            for ell, q in choices:
                if ell != length:
                    continue
                b = p - q
                l = bisect_left(off, p)
                r = bisect_right(off, p + ell) - 1
                # Align complete destination events to physically corresponding complete source events.
                can = [0, 0]
                bad = [0, 0]
                span = off[r] - off[l] if r >= l else 0
                for j in range(l, r):
                    a = off[j] - b
                    x = bisect_left(off, a)
                    for k, sym in enumerate((ids, raw)):
                        if (
                            off[x] == a
                            and x < len(sym)
                            and off[x + 1] == off[j + 1] - b
                            and sym[x] == sym[j]
                        ):
                            can[k] += off[j + 1] - off[j]
                        else:
                            bad[k] += 1
                alternatives.append((can[0], can[1], span, *bad))
            stats.append((length, *max(alternatives)))
            p += length
        a = np.asarray(stats)
        print(
            path,
            L,
            "pairs",
            len(a),
            "bytes",
            a[:, 0].sum(),
            "interior/total",
            round(sum(a[:, 3]) / sum(a[:, 0]), 4),
            "aligned_struct/total",
            round(sum(a[:, 1]) / sum(a[:, 0]), 4),
            "aligned_raw/total",
            round(sum(a[:, 2]) / sum(a[:, 0]), 4),
            "quantiles_no_matching_struct_event",
            np.quantile(a[:, 4], [0, 0.5, 0.9, 0.99, 1]),
            "max unmatched raw",
            max(a[:, 5]),
        )


for p in sys.argv[1:]:
    check(p)
