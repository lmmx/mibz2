"""Audit right-end, unmarked strict phases on the marked scalar W16 trace.

The phase grammar cost counts one 8-byte loser descriptor per retained long
join and one header per chosen phase. It excludes positioning metadata, child
reference encoding, padding, marks, scratch, and inline materialisation.
"""

from argparse import ArgumentParser
from collections import Counter
from itertools import groupby
from pathlib import Path

from phase_reference import compare_trace, initial, rle1


def census(text):
    trace, _, _ = compare_trace(*initial(text))
    lengths = {-1: 1}
    marked = {-1: True}
    events = []

    def size(word):
        return len(word) if isinstance(word, bytes) else lengths[word]

    def has_mark(word):
        return not isinstance(word, bytes) and marked[word]

    counts = Counter()
    for step, (source, image, a, b, u, v) in enumerate(trace):
        length = size(u) + size(v)
        marker = has_mark(u) or has_mark(v)
        lengths[step], marked[step] = length, marker
        key = None
        loser = -1
        if a != b and not marker:
            key, loser = (("source", source), image) if a > b else (("image", image), source)
        events.append((key, loser, length > 16))
        counts["all cuts"] += 1
        counts["all W16 retained rules"] += length > 16 or marker
        counts["all >16 joins"] += length > 16
    for key, group in groupby(events, key=lambda entry: entry[0]):
        if key is None:
            continue
        members = list(group)
        k = len(members)
        unique = list(dict.fromkeys(loser for _, loser, _ in members))
        for i, (_, loser, _) in enumerate(members):
            assert loser == unique[i % len(unique)]
        h = sum(retained for _, _, retained in members)
        counts["strict multi-cut phases"] += k >= 2
        counts["multi-cut phase steps"] += k if k >= 2 else 0
        counts["elided geometry visits"] += k - 1
        counts["geometry visits " + key[0]] += k - 1
        counts["phases with a revisited loser"] += len(unique) < k
        counts["visits to a loser already visited this phase"] += k - len(unique)
        counts["long joins in multi-cut phases"] += h if k >= 2 else 0
        if h >= 2:
            counts["phases with at least two long rules"] += 1
            counts["long rules grouped in those phases"] += h
            counts["duplicate W16 winner descriptors"] += h - 1
        for header in (8, 16, 24, 32):
            counts[f"gross bytes avoidable at {header}-byte header"] += max(0, 8 * h - header)
    return counts


if __name__ == "__main__":
    ap = ArgumentParser(description=__doc__)
    ap.add_argument("paths", nargs="+")
    args = ap.parse_args()
    for path in args.paths:
        result = census(rle1(Path(path).read_bytes()[:200000]))
        print(Path(path).name, dict(result), flush=True)
