import csv,sys
for file in sys.argv[1:]or ['lift.csv']:
    x=[{k:int(v)for k,v in r.items()}for r in csv.DictReader(open(file))if int(r['n'])>=500000]
    print(file,len(x))
    for cost in sorted({r['cost']for r in x}):
        z=[r for r in x if r['cost']==cost]
        print('cost',cost,{k:sum(r[k]for r in z) for k in z[0] if k not in ('block','cost','crc','top','width','deep')})
        print('max',{k:max(r[k]for r in z)for k in ('top','width','deep','area')})
