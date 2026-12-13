"""Aggregate path-order request counts after verifying the 233-block identity."""
import csv
from pathlib import Path
import statistics
import sys

here=Path(__file__).resolve().parent
with (here.parent/'block-ledger/blocks.csv').open() as f:
    expected=[(r['crc'],r['bwt_rows']) for r in csv.DictReader(f) if int(r['bwt_rows'])>=65536]
with open(sys.argv[1]) as f: rows=list(csv.DictReader(f))
print('p,pieces,reads,repeat_hits,distinct,median_live,peak_live,largest_piece_count')
for p in (1,2,4,8,16,32):
    group=[r for r in rows if int(r['p'])==p]
    assert [(r['crc'],r['n']) for r in group]==expected and len(group)==233
    def values(k): return [int(r[k]) for r in group]
    print(p,*(sum(values(k)) for k in ('pieces','reads','repeat_hits','distinct')),
          statistics.median(values('peak_live')),max(values('peak_live')),max(values('pieces')),sep=',')
