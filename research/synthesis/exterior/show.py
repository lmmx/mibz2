import csv,collections,sys
for f in sys.argv[1:]or['band.csv']:
    rows=[{k:int(v)for k,v in x.items()}for x in csv.DictReader(open(f))if int(x['n'])>=500000]
    for cost in sorted({x['cost']for x in rows}):
        a=[x for x in rows if x['cost']==cost]
        for x in a:
            assert x['seeds']==x['paid']+x['skips']
            assert x['paid']==x['bands']+x['w']-1
            assert x['cut']==x['join']+x['bands']-1
            assert x['bands']<=3*x['w']+1
        print(f,cost,len(a),collections.Counter(x['k']for x in a),max(x['longest']for x in a))
        print({k:sum(x[k]for x in a)for k in a[0]if k not in ('crc','longest','block','cost','k')})
a=[{k:int(v)for k,v in r.items()}for r in csv.DictReader(open('same.csv'))if int(r['n'])>=500000]
print('same.csv',len(a),{k:sum(x[k]for x in a)for k in a[0]if k not in ('block','longest')})
