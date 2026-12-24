"""Optimistic charge in ns/B for each horizon, direction and price."""
import csv
from collections import Counter
from pathlib import Path
import sys
for name in sys.argv[1:]:
    with Path('data',f'f-{name}.tsv').open() as f:
        sums=[Counter(),Counter()]
        for row in csv.DictReader(f,delimiter='\t'):
            sums[int(row['back'])].update({k:int(v) for k,v in row.items()})
    print(name, 'back n 32_fast 32_serial 32_high 128_fast 128_serial 128_high')
    for back,s in enumerate(sums):
        print(back,s['n'],*(f'{s[k]/s["n"]/1e6:.5f}' for k in s if '_' in k))
