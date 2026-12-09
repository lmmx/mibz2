"""Count maximal eligible inline equal-word runs in the verified scalar trace.

Each opportunity is a strict suffix of the current equal-word image group.
Locating the weighted suffix and representing a split incur separate costs.
"""
from argparse import ArgumentParser
from collections import Counter
from pathlib import Path
from cells_inline_packet_check import initial, compare_trace, rle1


def opportunities(trace):
    counts = Counter()
    prior = None
    length = 0
    members = set()
    def finish():
        for threshold in (2, 8):
            if length >= threshold:
                counts[f'batches >= {threshold}'] += 1
                counts[f'eliminated >= {threshold}'] += length - 1
        counts['max run'] = max(counts['max run'], length)
    for x, v, a, b, u, h in trace:
        eligible = (a > b and isinstance(u, bytes) and isinstance(h, bytes)
                    and len(u) + len(h) <= 16)
        signature = (x, u, h) if eligible else None
        if signature is None or signature != prior:
            finish()
            length = 0
            members.clear()
        if eligible:
            assert v not in members
            members.add(v)
            length += 1
        prior = signature
    finish()
    counts['elementary cuts'] = len(trace)
    return counts


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('paths', nargs='+')
    args = parser.parse_args()
    for path in args.paths:
        text = rle1(Path(path).read_bytes()[:200000])
        trace, _, _ = compare_trace(*initial(text))
        print(Path(path).name, dict(opportunities(trace)), flush=True)
