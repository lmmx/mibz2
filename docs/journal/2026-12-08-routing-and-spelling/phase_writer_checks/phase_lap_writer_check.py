"""Collapse repeated loser visits in strict same-winner phases, then emit.

The immutable rule for each changed loser is U^e V or V U^e. All equal-word
physical bands remain distinct. The test reads an elementary trace so it can
validate every exponent independently. The emitter needs only its phase DAG.
"""

from collections import Counter
from pathlib import Path
from random import Random
from itertools import product
import argparse

from phase_reference import compare_trace, initial
from phase_reference import marked_grammar, rle1


def model(text):
    labels, widths, primary = initial(text)
    trace, root, _ = compare_trace(labels, widths, primary)
    _, _, raw, raw_length, _, marked = marked_grammar(text)
    descriptors = [bytes([b]) for b in labels]
    groups = []
    lengths = []
    counts = Counter()

    def size(v):
        return lengths[v] if isinstance(v, int) else len(v)

    def phasekey(i):
        x, v, a, b, _, _ = trace[i]
        if a == b or marked[len(labels) + i]:
            return ("single", i)
        return ("left", x) if a > b else ("right", v)

    p = 0
    while p < len(trace):
        key = phasekey(p)
        end = p + 1
        while end < len(trace) and phasekey(end) == key:
            end += 1
        x, v, a, b, _, _ = trace[p]
        side = "left" if a > b else "right" if a < b else "tie"
        counts["strict" if a != b else "tie"] += end - p
        winner = descriptors[v] if side == "right" else descriptors[x]
        visits = {}
        for j in range(p, end):
            x, v = trace[j][:2]
            loser = x if side == "right" else v
            e, _ = visits.get(loser, (0, None))
            visits[loser] = (e + 1, j)
        group = []
        base = len(lengths)
        for loser, (exponent, last) in visits.items():
            v_word = descriptors[loser]
            total = size(v_word) + exponent * size(winner)
            assert raw_length[len(labels) + last] == total
            slot = trace[last][0] if side == "tie" else loser
            counts["repeat visits dropped"] += exponent - 1
            if exponent > 1:
                counts["distinct powered outputs"] += 1
            if total <= 16 and not marked[len(labels) + last]:
                data = winner * exponent
                descriptors[slot] = v_word + data if side == "right" else data + v_word
                counts["inline materializations"] += 1
            else:
                descriptors[slot] = len(lengths)
                lengths.append(total)
                group.append((v_word, exponent))
        if group:
            groups.append((side, winner, base, group))
        p = end
    raw_root = len(raw) - 1
    offset = 0
    while raw[raw_root]:
        a, b = raw[raw_root]
        if marked[a]:
            raw_root = a
        else:
            offset += raw_length[a]
            raw_root = b
    start = (-offset - 1) % len(text)
    counts["retained rules"] = len(lengths)
    assert not lengths or descriptors[root] == len(lengths) - 1
    return groups, lengths, start, counts


def check(text):
    groups, lengths, start, counts = model(text)
    if not lengths:
        return counts
    n = len(text)
    out = bytearray(n)
    pos = [None] * len(lengths)
    pos[-1] = start

    def size(node):
        return lengths[node] if isinstance(node, int) else len(node)

    def own(node, dest):
        if isinstance(node, int):
            assert pos[node] is None
            pos[node] = dest
        else:
            assert dest + len(node) <= n
            out[dest : dest + len(node)] = node

    for side, winner, base, entries in reversed(groups):
        for i in reversed(range(len(entries))):
            loser, exponent = entries[i]
            anchor = pos[base + i]
            assert anchor is not None
            if side == "right":
                loser_dest = anchor
                winner_dest = (anchor + size(loser)) % n
            else:
                winner_dest = anchor
                loser_dest = (anchor + exponent * size(winner)) % n
            own(loser, loser_dest)
            if side == "tie":
                own(winner, winner_dest)
            elif isinstance(winner, bytes):
                fill = winner * exponent
                assert winner_dest + len(fill) <= n
                out[winner_dest : winner_dest + len(fill)] = fill
            else:
                entries[i] = (winner_dest, exponent)
    for side, winner, base, entries in groups:
        if side == "tie" or isinstance(winner, bytes):
            continue
        src = pos[winner]
        length = size(winner)
        for dest, exponent in entries:
            end = dest + exponent * length
            assert 0 <= src <= n - length and 0 <= dest < end <= n
            assert src + length <= dest or end <= src
            out[dest:end] = out[src : src + length] * exponent
            counts["forward repeats or copies"] += 1
    assert out == text
    return counts


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--check", action="store_true")
    ap.add_argument("paths", nargs="*")
    opt = ap.parse_args()
    if opt.check:
        checked = 0
        for q, cap in ((2, 10), (3, 6)):
            for n in range(1, cap + 1):
                for letters in product(range(q), repeat=n):
                    t = bytes(letters)
                    if (t + t).find(t, 1) == n:
                        check(t)
                        checked += 1
        rng = Random(421)
        for i in range(400):
            motif = bytes(rng.randrange(5) for _ in range(rng.randint(8, 37)))
            check(motif * rng.randint(3, 24) + bytes([8]))
        print(checked, "small and 400 repetitive primitive marked texts", flush=True)
    for f in opt.paths:
        t = rle1(Path(f).read_bytes()[:200000])
        print(Path(f).name, dict(check(t)), flush=True)
