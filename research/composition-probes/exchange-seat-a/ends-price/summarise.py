"""Totals of bench.cpp output over all blocks. Usage: summarise.py CSV RUNS"""
import csv, sys
r = list(csv.DictReader(open(sys.argv[1])))
runs = int(sys.argv[2])
cols = ['wire1', 'wire2', 'wire3', 'c1', 'c2', 'c3', 'one', 'two', 'one_f', 'two_f', 'two_g', 'one_b', 'two_b', 's16']
m = sum(int(x['m']) for x in r); N = sum(int(x['N']) for x in r)
print(f'blocks {len(r)}, edges {m}, output bytes {N}, runs {runs}')
print('arm,ms,ns_per_run,ns_per_edge,ns_per_byte')
for c in cols:
    t = sum(float(x[c]) for x in r)
    print(f'{c},{t/1e6:.2f},{t/runs:.3f},{t/m:.2f},{t/N:.4f}')
