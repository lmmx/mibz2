import csv,sys
for f in sys.argv[1:] or ['nearest.csv']:
    x=[{k:int(v)for k,v in r.items()}for r in csv.DictReader(open(f))if int(r['n'])>=500000]
    p={(int(r['block']),int(r['tag'])):r for r in csv.DictReader(open('../insert/add.csv'))if r['method']=='2'}
    print(f)
    print('tag mode blocks r pop steps unit simple upper lower over extra cuts binary bands jump stack peak')
    for (t,m) in sorted({(r['tag'],r['mode'])for r in x}):
        z=[r for r in x if (r['tag'],r['mode'])==(t,m)]
        print(t,m,len(z),*[sum(r[k]for r in z)for k in 'r pop steps unit simple upper lower over extra cuts binary bands'.split()],*[max(r[k]for r in z)for k in ('jump','stack','peak')])
        for r in z:
            assert r['steps']+r['bands']==1+r['cuts']
            if m==2:
                a=p[r['block'],t]
                for k,h in zip('steps unit simple upper cuts binary bands'.split(),'steps unit simple heads cuts rules bands'.split()):
                    assert r[k]==int(a[h])
