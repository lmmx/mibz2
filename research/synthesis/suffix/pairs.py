import collections
import csv

rows = list(csv.DictReader(open('order.csv')))
total = collections.Counter()
last = {}
for row in rows:
    x = {k:int(v) for k,v in row.items()}
    if x['n'] < 500000:
        continue
    last[x['block']] = x
    total.update({k:x[k] for k in ('d','skip','power','active','step','carry','unit','split','ready')})
print('pairs', len(last), dict(total))
print('rules', sum(x['grammar'] for x in last.values()))
