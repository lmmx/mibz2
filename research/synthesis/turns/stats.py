import csv,sys
for file in sys.argv[1:]or ['height.csv']:
    x=[{k:int(v)for k,v in r.items()}for r in csv.DictReader(open(file))if int(r['n'])>=500000]
    print(file,len(x),{k:sum(r[k]for r in x)for k in x[0]if k not in ('block','crc','root','depth','top')})
    for k in ('depth','top'):
        if k in x[0]:print('max',k,max(r[k]for r in x))
