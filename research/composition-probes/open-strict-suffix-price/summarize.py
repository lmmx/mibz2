"""Deterministically reduce retained phase histogram rows; no timings inferred."""
import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('trace', type=Path)
    args = parser.parse_args()
    by_exit = defaultdict(Counter)
    by_side = defaultdict(Counter)
    histogram = Counter()
    blocks = set()
    exact = set()
    routes = defaultdict(set)
    events = Counter(ties=0, common=0, spirals=0, arena_returns=0, remaining_returns=0)
    total_bytes = 0
    current = None
    for line in args.trace.read_text().splitlines():
        row = line.split('\t')
        if row[0] == 'BLOCK':
            current = int(row[1])
            assert current not in blocks
            blocks.add(current)
        elif row[0] == 'EXACT':
            assert current == int(row[1]) and current not in exact
            exact.add(current)
            total_bytes += int(row[2])
        elif row[0] == 'EVENTS':
            stride, ties, common, spirals = map(int, row[1:5])
            routes[str(stride)].add(current)
            events.update(ties=ties, common=common, spirals=spirals)
            events[row[5] + '_returns'] += 1
        elif row[0] == 'PHASE':
            side, reason, k, scalar, deferred, count = row[1:]
            k, scalar, deferred, count = map(int, (k, scalar, deferred, count))
            assert k > 0 and scalar >= deferred and count > 0
            data = dict(phases=count, cuts=k*count, scalar_stores=scalar*count,
                        deferred_stores=deferred*count, saved_stores=(scalar-deferred)*count)
            by_exit[reason].update(data)
            by_side[side].update(data)
            histogram[k] += count
        else:
            raise ValueError(row)
    assert exact == blocks
    for reason in ['arena', 'common', 'remaining', 'reversal', 'seam', 'spiral', 'tie']:
        if reason not in by_exit:
            by_exit[reason].update(phases=0, cuts=0, scalar_stores=0, deferred_stores=0, saved_stores=0)
    total = sum(by_exit.values(), Counter())
    result = dict(blocks=len(blocks), decoded_bytes=total_bytes,
                  narrow_blocks=len(routes['4']), wide_blocks=len(routes['6']),
                  fallback_blocks=len(blocks - routes['4'] - routes['6']),
                  events=events, totals=total, by_exit=dict(sorted(by_exit.items())),
                  by_side=dict(sorted(by_side.items())),
                  distinct_loser_histogram={str(k): v for k,v in sorted(histogram.items())})
    print(json.dumps(result, indent=2, sort_keys=True))

if __name__ == '__main__':
    main()
