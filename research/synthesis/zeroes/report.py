import csv
from collections import defaultdict
sets=defaultdict(list)
for row in csv.DictReader(open("actual.csv")):
    a={k:int(v) for k,v in row.items()}
    sets[a['B']].append(a)
for v in sets.values():
    assert len(v)==431
print('B',*sets.keys())
for k in list(v[0])[2:]:
    print(k,*[(max if k=='maxgap' else sum)(r[k] for r in group) for group in sets.values()])
for k,f in [('charged bytes per payload byte',lambda r:32*(r['parts']-r['big'])),('shuffles',lambda r:r['up']+r['down']+r['masks'])]:
    print(k,*[round(sum(f(r) for r in group)/(sum(r['bits'] for r in group)/8),4) for group in sets.values()])
