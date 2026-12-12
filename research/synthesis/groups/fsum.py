import csv
from collections import defaultdict
d=defaultdict(list)
for z in csv.DictReader(open('forest.csv')):
    if not z.get('largest') or int(z['n'])<65536:continue
    row={k:int(v)for k,v in z.items()}
    d[row['cost'],row['type'],row['fee']].append(row)
names='ports breaks residual actions pieces holes selected skip pack total out in both'.split()
print('cost type fee blocks',*names,'peakdeg largest')
for k,v in sorted(d.items()):
    print(*k,len(v),*[sum(x[y]for x in v)for y in names],max(x['degree']for x in v),max(x['largest']for x in v))
