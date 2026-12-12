import csv,sys
from collections import defaultdict
for p in sys.argv[1:]or['trees.csv']:
    data=defaultdict(list); byblock=defaultdict(list)
    for z in csv.DictReader(open(p)):
        if int(z['n'])>=65536:
            row={k:int(v)for k,v in z.items()}
            data[row['price'],row['depth']].append(row)
            byblock[row['price'],row['block']].append(row)
    fields='r edges chosen adjacent cap parts items volume remaining nodes terms'.split()
    print(p,'price depth count',*fields,'maxheight','maxword')
    for k,v in sorted(data.items()):
        print(*k,len(v),*[sum(z[f] for z in v)for f in fields],max(z['height']for z in v),max(z['longest']for z in v))
    for price in sorted({k[0]for k in data}):
        print('last',price)
        for depth in (1,2,3,4,5,6,7,8):
            rows=[v[min(depth,len(v))-1]for k,v in byblock.items()if k[0]==price]
            print(depth,'collapsed',sum(r['remaining']==1 for r in rows),{k:sum(r[k]for r in rows)for k in ('remaining','parts','nodes','terms')},'max',max(r['remaining']for r in rows))
