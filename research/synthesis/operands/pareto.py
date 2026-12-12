import sys,csv
from collections import Counter
rows=[{k:int(v) for k,v in line.items()} for line in csv.DictReader(open(sys.argv[1]))]
print(len(rows),'books')
for k in 'front banks fine coarse lower_banks'.split():
    print(k,dict(sorted(Counter(a[k] for a in rows).items())))
    print(k,'bits',dict(sorted((i,sum(a['bits'] for a in rows if a[k]==i)) for i in set(a[k] for a in rows))))
print('search',sum(a['search'] for a in rows),max(a['search'] for a in rows))
print('occupied',sum(a['banks']*a['cap'] for a in rows),'padded',sum(a['banks']*256 for a in rows))
print('hardest',max(rows,key=lambda l:l['banks']))
