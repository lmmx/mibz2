"""Letters-only baseline for search.py's classes, and the smallest witnesses.

For each public class (n, k, q): the admissible texts are the rotations at rank q of the
admissible columns. A reader that learns only the text's letters in order needs, in the worst
case, the shortest prefix length l that leaves one admissible text; with p-step records along
the forward walk that is ceil((l-1)/p) probes (the first letter F[q] is public). Compare with the
exact minimax from minimax.csv. Usage: python3 -B baseline.py > baseline.csv
"""
import csv
from search import columns

def texts_of(n, k, q):
    F = [0] * k + [1] * (n - k)
    out = []
    for L, psi in columns(n, k):
        t, x = [], q
        for _ in range(n):
            t.append(F[x]); x = psi[x]
        out.append(tuple(t))
    return out

mm = {(int(r['n']), int(r['k']), int(r['q']), int(r['p'])): int(r['minimax'])
      for r in csv.DictReader(open('minimax.csv'))}
print('n,k,q,p,texts,letters_prefix_worst,letters_probes,minimax')
for (n, k, q, p), m in sorted(mm.items()):
    T = texts_of(n, k, q)
    worst = 0
    for t in T:
        l = 0
        while sum(1 for u in T if u[:l] == t[:l]) > 1:
            l += 1
        worst = max(worst, l)
    probes = 0 if worst <= 1 else -(-(worst - 1) // p)
    print(f'{n},{k},{q},{p},{len(T)},{worst},{probes},{m}')
