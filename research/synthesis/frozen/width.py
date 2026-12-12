import csv,sys
for file in sys.argv[1:]or ['width.csv']:
    x=[{k:int(v)for k,v in r.items()}for r in csv.DictReader(open(file))if int(r['n'])>=500000]
    print(file,len(x),{k:sum(r[k]for r in x)for k in x[0]if k not in ('k','block','longest')})
    print(max(r['longest']for r in x))
    prev={int(r['block']):r for r in csv.DictReader(open('core.csv'))if r['k']=='1'}
    for r in x:
        y=prev[r['block']]
        for k,m in zip(('initial','open','first','edges','vertices','mass'),('initial','opened','smooth','edges','vertices','mass')):
            assert r[k]==int(y[m])
