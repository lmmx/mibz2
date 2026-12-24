"""Judge the frozen wall test from the raw ns columns (round, stock, replay)."""

from pathlib import Path
from statistics import median

rows = [list(map(int, s.split())) for s in Path(__file__).with_name("times.tsv").read_text().splitlines()]
assert [r for r, _, _ in rows] == list(range(10))
ratios = [pair / base for r, base, pair in rows if r]
wins = sum(x < 1 for x in ratios)
print("control ms", median(base for r, base, _ in rows if r) / 1e6)
print("replay ms", median(pair for r, _, pair in rows if r) / 1e6)
print("paired ratio", median(ratios), "range", min(ratios), max(ratios), "wins", wins)
print("advance" if median(ratios) <= 0.99 and wins >= 7 else "STOP")
