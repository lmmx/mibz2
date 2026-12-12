import csv
rows=list(csv.DictReader(open("firstwrite.tsv"),delimiter="\t"))
for h,k in [(0,1),(0,0),(16,1)]:
    z=[x for x in rows if int(x['h'])==h and int(x['leaf'])==k]
    assert len(z)==431
    r={f:(max if f in ("depth","maxcopy","capacity") else sum)(int(x[f]) for x in z) for f in z[0] if f not in ("leaf","h","block")}
    print(h,k,r)
    print('logical bytes',r['bands']+r['symbols']+r['shortB']+r['longB'])
