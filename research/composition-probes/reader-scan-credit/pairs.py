"""Symbol-weighted optimistic overlap on release input, excluding stream crossings."""
import csv
from itertools import groupby
from pathlib import Path
root = Path(__file__).resolve().parent.parent
with (root/'loan-residency/blocks.tsv').open() as a, (root/'exchange-seat-b/block-ledger/blocks.csv').open() as b:
    blocks = []
    for row, info in zip(csv.DictReader(a, delimiter='\t'), csv.DictReader(b), strict=True):
        assert row['out']==info['output_bytes'] and row['encoded']==info['bwt_rows']
        blocks.append((info['window'],int(row['symbols'])))


def overlap(weights):
    x = y = prev = 0
    for w in weights:
        x, y, prev = y, max(y,x+min(prev,w)), w
    return y


total = sum(w for _,w in blocks)
tiny = [w for _,w in blocks if w<=845]
print(len(blocks),total,len(tiny),sum(tiny),sum(tiny)/total)
for cutoff in [0,845]:
    best = sum(overlap(w for _,w in g if w>cutoff) for k,g in groupby(blocks,lambda b:b[0]))
    print(cutoff, best, best/total)
