"""Exact hits for a direct-mapped candidate indexed only by operand lengths.

Consumes unmarked long W16 births only. Each slot stores one representative
(length and physical rule offset). A hit needs exact verification; a miss is
permitted to allocate an additional spelling-equivalent rule. This script
counts comparisons and materialisations, not processor cycles.
"""

import argparse
from collections import Counter
from pathlib import Path

from w16_proxy_overlay_check import marked_grammar, rle1


def run(rules, size, labels, marked, slots, split=False):
    if slots < 1 or slots & (slots - 1):
        raise ValueError("slot count must be a positive power of two")
    table = [None] * slots
    short = [bytes([v]) for v in labels]
    rep = list(range(len(rules)))
    stats = Counter()
    for v in range(len(labels), len(rules)):
        a, b = rules[v]
        w = size[v]
        short.append(short[a] + short[b] if w <= 16 else None)
        if marked[v] or w <= 16:
            continue
        stats["eligible"] += 1
        if split:
            bits = (slots.bit_length() - 1) // 2
            j = ((size[a] << bits) | (size[b] & ((1 << bits) - 1))) & (slots - 1)
        else:
            j = w & (slots - 1)
        z = table[j]
        good = False
        if z is not None and size[z] == w:
            stats["candidate record loads"] += 1
            c, d = rules[z]
            if size[a] == size[c]:
                stats["matching size split"] += 1
                good = True
                for x, y in ((a, c), (b, d)):
                    if x == y or (size[x] > 16 and rep[x] == rep[y]):
                        continue
                    if size[x] > 16:
                        good = False
                        break
                    if size[x] > 1:
                        stats["short content comparisons"] += 1
                    if short[x] != short[y]:
                        good = False
                        break
        if good:
            rep[v] = z
            stats["hits"] += 1
            stats[("arity", int(size[a] > 16) + int(size[b] > 16))] += 1
        else:
            table[j] = v
    return rep, stats


def check(rules, sz, labels, marked, rep):
    names = []
    table = {}
    for v, ab in enumerate(rules):
        key = labels[v] if ab is None else tuple(names[c] for c in ab)
        names.append(table.setdefault(key, len(table)))
        assert names[v] == names[rep[v]]
        assert rep[v] == v or not marked[v]


def main(path):
    _, _, ru, sz, lab, m = marked_grammar(rle1(Path(path).read_bytes()[:200000]))
    print(path)
    for s in (1, 8, 64, 256, 1024):
        for split in [False] if s <= 1 else [False, True]:
            rep, stat = run(ru, sz, lab, m, s, split)
            check(ru, sz, lab, m, rep)
            print(s, "split" if split else "total", dict(stat))


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("paths", nargs="+")
    for p in ap.parse_args().paths:
        main(p)
