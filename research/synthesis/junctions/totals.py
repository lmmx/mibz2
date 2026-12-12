import csv,sys,statistics
for p in sys.argv[1:] or ['peel.csv']:
    rows=[{k:int(v) for k,v in r.items()}for r in csv.DictReader(open(p))if int(r['n'])>=65536]
    for h in sorted({k['order'] for k in rows}):
        a=[k for k in rows if k['order']==h]
        print(p,h,len(a),sum(k['links']==1 for k in a),'complete')
        print({k:sum(z[k]for z in a)for k in a[0]if k not in ('block','order')})
        for k in ('links','mass','junctions','moves','most','widest'):
            x=sorted(r[k]for r in a)
            print(k,x[0],int(statistics.median(x)),x[len(x)*9//10],x[-1])
