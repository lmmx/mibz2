import csv,sys
a=[{j:int(v)for j,v in r.items()}for r in csv.DictReader(open(sys.argv[1]))]
b={int(r['i']):r for r in csv.DictReader(open('../addresses/actual.csv'))if r['k']=='J'}
print('lanes stride policy cuts calls closes hits cross issued peak rounds waits tail admit competing longest simultaneous efficiency')
for w,s in [(8,256),(16,64),(32,16)]:
 for k in range(3):
    t=[r for r in a if (r['b'],r['s'],r['k'])==(w,s,k)]
    assert [r['i'] for r in t]==list(range(431))
    for r in t:
        assert r['rounds']*w==sum(r[j] for j in ('calls','cuts','closes','wait','tail'))
        for p,q in [('calls','calls'),('hits','hits'),('keep','issued'),('closes','push')]:assert r[p]==int(b[r['i']][q])
    U=lambda x:sum(r[x]for r in t)
    print(w,s,k,*[(max if j in ('peak','longest','busy')else sum)(r[j]for r in t)for j in list(t[0])[4:]],f"{(U('calls')+U('closes')+431)/(w*U('rounds')):.5f}")
