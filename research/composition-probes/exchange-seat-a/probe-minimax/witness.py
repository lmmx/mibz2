"""Smallest witnesses: (a) a class where one probe ends the walk early; (b) the smallest class
where successor ranks beat the letters-only baseline. Usage: python3 -B witness.py"""
import csv
from search import columns

def show(n, k, q, p, steps):
    F = [0] * k + [1] * (n - k)
    ab = lambda s: ''.join('ab'[c] for c in s)
    print(f'class n={n} k={k} (a count) q={q} p={p}; F={ab(F)}')
    for L, psi in columns(n, k):
        t, ranks, x = [], [], q
        for _ in range(n):
            t.append(F[x]); ranks.append(x); x = psi[x]
        print(f'  L={ab(L)} text(q)={ab(t)} forward ranks from q={ranks[:steps+1]}')

rows = list(csv.DictReader(open('baseline.csv')))
mm = [r for r in rows if r['p'] == '1' and int(r['minimax']) < int(r['letters_probes'])]
a = min((r for r in csv.DictReader(open('minimax.csv')) if r['p'] == '1' and int(r['minimax']) < int(r['walk'])),
        key=lambda r: (int(r['n']), int(r['minimax']) - int(r['walk'])))
print('(a) earliest stop against the walk:', dict(a))
show(int(a['n']), int(a['k']), int(a['q']), 1, int(a['minimax']))
b = min(mm, key=lambda r: (int(r['n']), int(r['minimax']) - int(r['letters_probes'])))
print('(b) ranks beat letters:', dict(b))
show(int(b['n']), int(b['k']), int(b['q']), 1, int(b['letters_probes']))
