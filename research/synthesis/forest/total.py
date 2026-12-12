import csv,sys
for file in sys.argv[1:]or ['forest.csv']:
    x=[{k:int(v)for k,v in r.items()}for r in csv.DictReader(open(file))if int(r['n'])>=500000]
    print(file,len(x),{k:sum(r[k]for r in x)for k in x[0]if k not in ('block','crc','live','depth','top','peak')})
    for k in ('depth','top','live','peak'):
        if k in x[0]:print(k,'median',sorted(r[k]for r in x)[len(x)//2],'max',max(r[k]for r in x))
