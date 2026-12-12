import csv
from collections import defaultdict
import sys
for path in sys.argv[1:] or ['run.csv']:
    rows=defaultdict(list)
    for z in csv.DictReader(open(path)):
        if not z['paid'] or int(z['n'])<65536:
            continue
        d={k:int(v)for k,v in z.items()}
        rows[d['kind'],d['settle'],d['cap'] if d['kind']>=6 else 0].append(d)
    m=rows[0,0,0]
    print(path,len(m),{k:sum(d[k]for d in m)for k in 'n v e afind bfind asum bsum aw bw lower lower8 lower16'.split()})
    print('maxima',{k:max(d[k]for d in m)for k in 'amax bmax wmax'.split()})
    fields='active records volume more8 more16 past future skipped moves visits paid'.split()
    print('kind settle cap size',*fields,'longest')
    for k,v in sorted(rows.items()):
        print(*k,len(v),*[sum(z[f]for z in v)for f in fields],max(z['longest']for z in v))
circle=[{k:int(v) for k,v in row.items()}for row in csv.DictReader(open('circ.csv')) if row.get('bmax') and int(row['n'])>=65536]
print('Unmarked',len(circle),{k:sum(t[k]for t in circle)for k in 'finite lower lower8 lower16'.split()})
