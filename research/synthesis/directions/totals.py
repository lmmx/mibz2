import csv,sys
from collections import defaultdict
from statistics import median
for path in sys.argv[1:] or ['run.csv']:
    data=defaultdict(list)
    for z in csv.DictReader(open(path)):
        if not z.get('entries')or int(z['n'])<65536:continue
        row={k:int(v)for k,v in z.items()}
        data[row['policy'],row['block']].append(row)
    for mode in sorted({k[0]for k in data}):
        cases=[v for k,v in data.items()if k[0]==mode]
        first=[v[0]for v in cases]
        print(mode,len(cases),'first', {s:sum(v[s]for v in first) for s in ('births','meets','mass','nextv','tests','implications')}, 'peak',min(v['peak']for v in first),median(v['peak']for v in first),max(v['peak']for v in first))
        print('last', {s:sum(v[-1][s] for v in cases) for s in ('nodes','levels','entries')},'max stages',max(map(len,cases)))
        print('total', {s:sum(a[s]for v in cases for a in v)for s in 'e cycles rot legs labels powers tests vars implications'.split()})
        print('residual',*[sum(v[min(len(v)-1,j)]['mass']for v in cases)for j in range(7)])
        if 'rounds'in first[0]:
            print('trials',{a:sum(w[a]for v in cases for w in v)for a in ('flips','tried','improved')},'most sweeps',max(w['rounds']for v in cases for w in v))
