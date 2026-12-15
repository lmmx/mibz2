"""Aggregate complete shuffled rounds, by physical input block."""
import statistics
import sys
from collections import defaultdict

for name in sys.argv[1:]:
    blocks = defaultdict(dict)
    meta = {}
    for line in open(name):
        b, r, a, elapsed, *counts = map(int, line.split())
        assert meta.setdefault(b,counts) == counts
        assert (r,a) not in blocks[b]
        blocks[b][r,a] = elapsed
    assert sorted(blocks) == list(range(233))
    trials = max(r for r,a in blocks[0])
    ids = [(r,a) for r in range(1,trials+1) for a in range(3)]
    assert all(sorted(d)==ids for d in blocks.values())
    print(name, len(blocks), "narrow calls,", trials, "passes")
    print("strips n nodes steps bands long_bytes", *map(sum,zip(*meta.values())))
    sums = []
    for a in range(3):
        rows=[statistics.median(d[r,a] for r in range(1,trials+1)) for d in blocks.values()]
        sums.append(sum(rows))
        print(["stock","paired","variant"][a],"%.3f ms, %.4fx stock, %.4fx best control"%(
              sums[a]/1e6, sums[a]/sums[0],sums[a]/min(sums[:2])))
