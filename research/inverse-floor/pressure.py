from tolls import read
from collections import Counter
rows=read('pressure')
s=Counter()
for a,b in zip(rows,read('reflect')[12::26]):
    assert (a['block'],a['k'],a['hash'])==(b['i'],b['k'],b['hash'])
    assert a['base']+a['poor']==a['active']
    s.update(a)
assert len(rows)==431
print('totals / peaks')
for key in list(s)[4:]:print(key,s[key],max(a[key] for a in rows))
print('k total same at most8 bits max distinct maxbits')
for k in range(1,17):
    data=[a for a in read('pressure_lines') if a['k']==k]
    print(k,sum(a['count'] for a in data),sum(a['count'] for a in data if a['distinct']==1),
          sum(a['count'] for a in data if a['bits']<=8),max(a['distinct'] for a in data),max(a['bits'] for a in data))
