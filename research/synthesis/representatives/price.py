import csv,statistics as st,sys
from collections import defaultdict
a=defaultdict(dict)
for r in csv.DictReader(open(sys.argv[1])):
    i=int(r['round'])
    if i:a[i][r['arm']]=int(r['us'])
print(len(a),'rounds excluding 0')
assert all(g.keys()==a[1].keys() for g in a.values())
for k in sorted(a[1],key=lambda k:st.median(g[k] for g in a.values())):
    x=[g[k]/1000 for g in a.values()]
    ref='bytes' if k in ('packets','lane4','lane8','bytes','make','save','loan','headers') else 'id_emit' if k.endswith('_emit') else 'old'
    z=[g[k]/g[ref] for g in a.values()]
    print('%-12s %7.3f (%7.3f..%7.3f) vs %-7s %.4f %.4f..%.4f %d wins'%(k,st.median(x),min(x),max(x),ref,st.median(z),min(z),max(z),sum(v<1 for v in z)))
