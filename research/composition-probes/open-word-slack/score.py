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
