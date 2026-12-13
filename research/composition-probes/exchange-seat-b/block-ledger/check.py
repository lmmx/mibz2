"""Check the replay against the shipped driver fold and the forest ledger on all large blocks."""
import csv
from pathlib import Path
import sys

here = Path(__file__).resolve().parent
routing = here.parents[3] / 'docs/journal/2026-12-08-routing-and-spelling'
with Path(sys.argv[1]).open() as f:
    blocks = list(csv.DictReader(f))
with (routing / 'allsup_symmetry/leap/forest/forest.csv').open() as f:
    forest = [r for r in csv.DictReader(f) if r['sep']=='58']
large = [r for r in blocks if int(r['bwt_rows'])>=65536]
small = [r for r in blocks if int(r['bwt_rows'])<65536]
assert len(blocks)==431 and len(large)==len(forest)==233
assert all((a['crc'],a['bwt_rows'],a['output_bytes'])==(b['crc'],b['n'],b['decoded'])
           for a,b in zip(large,forest))
for subset in [blocks,large,small]:
    fold = 0
    for r in subset:
        fold = ((fold<<5 | fold>>59) & ((1<<64)-1)) ^ int(r['crc'])
    print(len(subset),sum(int(r['bwt_rows']) for r in subset),
          sum(int(r['output_bytes']) for r in subset),f'{fold:016x}')
    if subset is blocks:
        assert fold==0xea01be46014b9a05
