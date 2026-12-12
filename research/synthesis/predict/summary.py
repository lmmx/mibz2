import csv,sys,collections
for file in sys.argv[1:]or ['stats.csv']:
    x=[{k:int(v)for k,v in r.items()}for r in csv.DictReader(open(file))if int(r['n'])>=500000]
    print(file,len(x))
    fields=[k for k in x[0]if k not in ('cost','block','n','r')]
    print('price',*fields)
    for cost in sorted({r['cost']for r in x}):
        z=[r for r in x if r['cost']==cost]
        print(cost,*[sum(r[k]for r in z)for k in fields])
