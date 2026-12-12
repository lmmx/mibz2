import csv,sys,collections
for file in sys.argv[1:]or ['core.csv']:
    x=[{k:int(v)for k,v in r.items()}for r in csv.DictReader(open(file))if int(r['n'])>=500000]
    fields=[k for k in x[0]if k not in ('block','n','r','k','peak')]
    print(file,len(x));print(*fields)
    for k in sorted(set(r['k']for r in x)|{99}):
        z=list({r['block']:r for r in x if r['k']<=k}.values())
        print(k,len(z),*[sum(r[c]for r in z)for c in fields])
    print(collections.Counter(r['k']for r in z))
    print([r['block']for r in z if r['k']==5])
