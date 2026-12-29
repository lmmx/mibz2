"""Repeat every refusal with each file in its own process. Keep S/S and all raw fields."""
import csv
from pathlib import Path
import subprocess
import sys

w, arm = Path(sys.argv[1]), sys.argv[2]
d = w / 'results' / arm
with (d / 'one.tsv').open() as f:
    rows = list(csv.DictReader(f, delimiter='\t'))
print("input\tS\tarm\tS2", flush=True)
for r in rows:
    if all('/-/' in r[k] for k in ('stock', 'guarded')):
        continue
    name = r['input']
    def run(a):
        out = subprocess.check_output([w/'bin'/f'split-{a}', '1', '1', w/'cases'/name], text=True)
        key, reading = out.split()
        assert key == name
        return reading
    print(name, run('S'), run(arm), run('S'), sep='\t', flush=True)
