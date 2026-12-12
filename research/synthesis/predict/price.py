import csv,sys
for file in sys.argv[1:]or ['cut.csv']:
    x=[{k:int(v)for k,v in r.items()}for r in csv.DictReader(open(file))if int(r['n'])>=500000]
    print(file,len(x))
    fields=[k for k in x[0]if k not in ('cost','block','n','r','toll')]
    print('price toll',*fields)
    for cost,toll in sorted({(r['cost'],r['toll'])for r in x}):
        z=[r for r in x if r['cost']==cost and r['toll']==toll]
        print(cost,toll,*[sum(r[k]for r in z)for k in fields])
