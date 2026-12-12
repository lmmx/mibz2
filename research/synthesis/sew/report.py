import csv,collections,sys,statistics
for path in sys.argv[1:]or ['scan.csv']:
    rows=[{k:int(v)for k,v in x.items()}for x in csv.DictReader(open(path))]
    for key in sorted({x.get("tails",0) for x in rows}):
        a=[x for x in rows if x.get('tails',0)==key and x['block']>=0 and x['n']>=500000]
        print(path,len(a),{k:sum(x[k]for x in a)for k in a[0] if k not in ('crc','block')})
        for k in ('peak','live','depth','bytes','saved','lags','arena','front','replay','distinct','rounds','nrule','stack'):
            if k in a[0]:
                w=sorted(x[k] for x in a)
                print(k,w[0],w[len(w)//2],w[-1])
