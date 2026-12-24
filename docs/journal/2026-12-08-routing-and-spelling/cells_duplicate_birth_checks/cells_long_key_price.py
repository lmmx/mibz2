"""Audit unmarked long joins using progressively stronger names for short operands.

The k-byte policy normalises short operands by (length, bytes) only at a
long join. Longer inline operands keep their actual allocation identity.
No marked node can share a representative. Word equality decisions are exact.
"""

import argparse
from collections import Counter
from pathlib import Path

from w16_proxy_overlay_check import marked_grammar, rle1


def quotient(rules, lengths, labels, marks, k, only_two=False):
    alias = list(range(len(rules)))
    packed = [bytes([v]) for v in labels]
    table = {}
    arities = Counter()
    probes = inline_uses = inline_bytes = 0
    duplicate_count = 0
    for v in range(len(labels), len(rules)):
        a, b = rules[v]
        if lengths[v] <= 16:
            packed.append(packed[a] + packed[b])
            continue
        packed.append(None)
        if marks[v]:
            continue
        ds = sum(lengths[x] > 16 for x in (a, b))
        if only_two and ds != 2:
            continue
        key = []
        for x in (a, b):
            if lengths[x] > 16:
                key.append(("long", alias[x]))
            elif lengths[x] == 1:
                key.append(("byte", packed[x]))
            elif lengths[x] <= k:
                key.append(("inline", packed[x]))
                inline_uses += 1
                inline_bytes += lengths[x]
            else:
                key.append(("offset", x))
        probes += 1
        pair = tuple(key)
        old = table.get(pair)
        if old is None:
            table[pair] = v
        else:
            alias[v] = old
            arities[ds] += 1
            duplicate_count += 1
    return duplicate_count, [arities[i] for i in range(3)], probes, inline_uses, inline_bytes


def run(t, name):
    _, _, rules, lengths, labels, marks = marked_grammar(t)
    u = sum(w > 16 and not m for w, m in zip(lengths, marks))
    print(f"{name}: encoded={len(t)} cells={len(rules) - len(labels)} eligible={u}")
    for k in (1, 2, 4, 8, 16):
        d, counts, p, i, b = quotient(rules, lengths, labels, marks, k)
        print(
            " keys up to",
            k,
            "bytes: removed rules",
            d,
            "by #long children",
            counts,
            "extra inline operand readings/bytes",
            i,
            b,
        )
    d, counts, p, i, b = quotient(rules, lengths, labels, marks, 1, only_two=True)
    assert d == 0
    print(" long-long only, physical operands: duplicate hits", d, "/", p)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("paths", nargs="+")
    for path in p.parse_args().paths:
        run(rle1(Path(path).read_bytes()[:200000]), path)
