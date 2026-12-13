"""Compare the independent recount with #3156's carried.tsv, row by row.

independent.tsv: block group bytes lines pieces visits unaligned aligned peak coalesced bad identity
carried.tsv:     block group bytes lines visits cuts held attempts hits near page wide
"""
import gzip
import statistics
import sys

mine = [line.split("\t") for line in open(sys.argv[1]).read().splitlines()]
theirs = [line.split("\t") for line in gzip.open(sys.argv[2], "rt").read().splitlines()]
assert len(mine) == 341, len(mine)
assert len(theirs) == 341, len(theirs)
cols = "block group bytes lines pieces visits unaligned aligned peak coalesced bad identity".split()
rows = [dict(zip(cols, map(int, r))) for r in mine]
for r, t in zip(rows, theirs):
    t = list(map(int, t))
    assert (r["block"], r["group"], r["bytes"], r["lines"]) == tuple(t[:4]), (r, t)
    assert r["bad"] == 0 and r["identity"] == 1, r
    assert r["visits"] == r["lines"] + r["unaligned"], r
    assert (r["visits"], r["unaligned"], r["peak"]) == (t[4], t[5], t[6]), (r, t)


def line(name, values):
    print(f"{name} {sum(values)} {min(values)} {statistics.median(values)} {max(values)}")


print("all 341 rows equal on block, group, bytes, lines, visits, unaligned cuts, peak held")
print("field total min median max")
for k in ("lines", "pieces", "visits", "unaligned", "aligned", "peak", "coalesced"):
    line(k, [r[k] for r in rows])
ratio = [r["visits"] / r["lines"] for r in rows]
print(f"visits/lines total {sum(r['visits'] for r in rows) / sum(r['lines'] for r in rows):.6f} "
      f"worst {max(ratio):.6f}")
print(f"coalesced/lines total {sum(r['coalesced'] for r in rows) / sum(r['lines'] for r in rows):.6f}")
print(f"peak held payload bytes {max(r['peak'] for r in rows) * 64}")
print(f"blocks {len({r['block'] for r in rows})}")
