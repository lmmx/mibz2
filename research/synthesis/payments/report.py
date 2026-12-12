from collections import defaultdict
import csv
v=defaultdict(list)
for row in csv.DictReader(open('actual.csv')):
    r={k:int(w) for k,w in row.items()}
    if r['n']>=4:v[r['equal'],r['strict']].append(r)
print(*v)
for h in list(r)[3:]:
    print(h,*[(max if h.endswith('degree') else sum)(a[h] for a in y) for y in v.values()])
for x in ('number','delta','reserve','overlap','seam'):
    print('blocks invariant',x,*[sum(not a[x+'_vars'] for a in y) for y in v.values()])
print('blocks exact and unconditional on switches',*[sum(not (a['delta_vars'] or a['overlap_vars'] or a['seam_vars']) for a in y) for y in v.values()])
