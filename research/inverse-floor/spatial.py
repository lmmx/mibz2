import csv
from statistics import median
from collections import defaultdict
g=defaultdict(list)
with open('spatial.tsv') as f:
    for r in csv.DictReader(f,delimiter='\t'):
        x={k:int(v)for k,v in r.items()};i=x['block'];a=g[i]
        if a:assert a[-1]['last']+32<=x['first']
        assert x['orders0']*x['orders1']>=1<<34
        assert x['group']==len(a)+1
        a.append(x)
assert set(g)=={1,3,5,7,9,270}
print('block groups hits nulls search_s median_twists total changed_units of 1 8 16 32 64 256')
for i,y in g.items():
    a=[v for v in y if v['twists']]
    print(i,len(y),len(a),len(y)-len(a),round(sum(v['us']for v in y)/1e6,4),
          median(v['twists']for v in a),*[sum(v[k]for v in a)for k in ('single','byte8','byte16','byte32','byte64','byte256')])
