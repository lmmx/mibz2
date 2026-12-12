import csv,sys,statistics
for path in sys.argv[1:]or ['stack.csv','ranges.csv']:
    rows=[{k:int(v)for k,v in x.items()}for x in csv.DictReader(open(path))if int(x['n'])>=500000]
    for key in sorted({x['k']for x in rows}):
        a=[x for x in rows if x['k']==key]
        print(path,len(a),key,{k:sum(x[k]for x in a)for k in a[0] if k not in ('crc','block','k','peak','maxd','maxloop')})
        for k in ['peak','maxd','maxloop']:
            w=sorted(x[k] for x in a)
            print(k,w[0],w[len(w)//2],w[-1])
