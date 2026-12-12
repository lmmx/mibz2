import csv,sys
for f in sys.argv[1:] or ['chain.csv']:
    a=[{k:int(v)for k,v in r.items()}for r in csv.DictReader(open(f))if int(r['n'])>=500000]
    print(f)
    print("cut bits exact runs levels live acted steps unit equal simple pure scan skip cuts prep binary bands most peak")
    for t,q,o in sorted({(r['tag'],r['bits'],r['order'])for r in a}):
        x=[r for r in a if (r['tag'],r['bits'],r['order'])==(t,q,o)]
        for r in x:
            assert r['steps']-r['equal']==r['cuts']-r['prep']
            assert r['bands']+r['steps']==1+r['cuts']
        print(t,q,o,len(x),*[sum(r[k] for r in x)for k in 'levels live acted steps unit equal simple pure scan skip cuts prep binary bands'.split()],*[max(r[k]for r in x)for k in ('max','peak')])
