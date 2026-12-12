import csv,sys
for file in sys.argv[1:]or ['tile.csv']:
    x=[{k:int(v)for k,v in r.items()}for r in csv.DictReader(open(file))if int(r['n'])>=500000]
    keys=('cost','absorb','group')
    fields=[k for k in x[0]if k not in (*keys,'block','n','r','maxlist','longest','crc')]
    print(file,len(x))
    print(*keys,'count',*fields,'maxlist','longest')
    for key in sorted({tuple(r[k]for k in keys)for r in x}):
        z=[r for r in x if key==tuple(r[k]for k in keys)]
        print(*key,len(z),*[sum(r[k] for r in z)for k in fields],*[max(r[k]for r in z)for k in ('maxlist','longest')])
