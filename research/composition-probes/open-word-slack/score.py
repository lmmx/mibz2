"""Columns and pre-frozen paired reductions, no filtering other than warmup."""
from pathlib import Path
from statistics import median
import sys

rows = [line.split() for line in Path(sys.argv[1]).read_text().splitlines()]
names = """steps nodes closed joins cold extensions prepend fresh logical vector_bytes
           avoided used avoided_vector dropped stock_stop candidate_stop limit""".split()
counts = [list(map(int, row[1:])) for row in rows if row[0] == "counts"]
assert counts and all(len(row) == len(names) for row in counts)
totals = dict(zip(names, map(sum, zip(*counts))))
seal = [list(map(int, row[1:])) for row in rows if row[0] == "seal"]
assert len(seal) == len(counts)
print("blocks", len(counts), "totals", totals)
print("max stock / arm / arena", [max(col) for col in list(zip(*counts))[-3:]])
print("bands, lens, spelling, inline capacity, spelling capacity, metadata")
print("sum", list(map(sum, zip(*seal))))
print("max", list(map(max, zip(*seal))))
print("saved vector share", totals["avoided_vector"] / totals["vector_bytes"])
print("saved logical share", totals["avoided"] / totals["logical"])
print("net tape", totals["candidate_stop"] - totals["stock_stop"])
print("metadata byte writes", 2 * totals["fresh"] + totals["extensions"])
print("word descriptor byte writes", 4 * (totals["steps"] - totals["closed"]))
print("arena bytes", 16 * max(row[1] for row in counts))
failures = [row for row in rows if row[0]=="retry"]
print("retry attempts", failures)
timing = {}
for row in rows:
    if row[0] == "time":
        r, slot, arm, blocks, retries, through_seal, full = map(int, row[1:])
        assert blocks == len(counts)
        if arm==2: assert retries==len(failures)
        if arm==0: assert retries==0
        assert (r, arm) not in timing
        timing[r, arm] = through_seal, full
assert len(timing) == 39
for i, stage in enumerate(["through seal", "full"]):
    for arm in range(3):
        t = [timing[r, arm][i] for r in range(12)]
        ratios = [t[r] / timing[r, 0][i] for r in range(12)]
        matched = [t[r] / timing[r, 1][i] for r in range(12)]
        print(stage, arm, "ns", median(t), "vs BM8", median(ratios),
              "wins", sum(x < 1 for x in ratios), "vs checked", median(matched))

# The same split in a separate untimed allocation census. Includes the
# stock inline-short retry (four u32 words per nonempty grammar rule).
path = Path(sys.argv[1])
memory = [list(map(int, line.split())) for line in
          path.with_name(path.stem + "-memory.txt").read_text().splitlines()]
for arm in (0, 2):
    m = [row for row in memory if row[0] == arm]
    assert len(m) == len(counts)
    assert [r[10:] for r in m] == [r[:2] for r in seal]
    print("arm", arm, "selected capacities peak bytes", max(sum(r[3:9]) for r in m))
    print("arm", arm, "sum sealed storage", sum(r[9] for r in m))
    print("arm", arm, "max capacity vector", [max(c) for c in list(zip(*m))[3:9]])
    print("arm", arm, "steps", sum(r[1] for r in m))
rebuilds = [row for row in m if row[2]]
assert len(rebuilds) == len(failures)
retry_rules = sum(r[2] for r in rebuilds)
retry_steps = sum(r[1] for r in rebuilds)
print("rebuild rule count and bytes", retry_rules, retry_rules*16)
print("candidate nonempty joins including rebuild", totals["joins"] + retry_rules)
print("candidate steps including rebuild", totals["steps"] + retry_steps)
print("descriptor writes including rebuild bytes", 4*(totals["steps"]-totals["closed"] + retry_steps))
for c in counts:
    assert c[15] == 256 + c[8] - c[10] - c[11] + 34 * c[7]
    assert c[4] == c[5] + c[7]
    assert c[15] <= c[16]

# Complete blocks can be compared byte for byte. For the two refused
# attempts the denominator is only the work up to the attempted join.
complete = [r for r in counts if r[14] == r[8] + 256]
assert len(complete) + len(failures) == len(counts)
print("complete blocks", len(complete))
print("complete totals", dict(zip(names, map(sum, zip(*complete)))))
print("received ordinary fallback", [i+1 for i,r in enumerate(m) if r[2]])
print("observed paired full ratios", sorted(round(timing[r,2][1]/timing[r,0][1], 3) for r in range(12)))
for i in range(12):
    for arm in range(3):
        assert timing[i,arm][1] > timing[i,arm][0] > 0
