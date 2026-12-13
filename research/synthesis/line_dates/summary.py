import csv,sys
r=list(csv.DictReader(open(sys.argv[1])))
print(*list(r[0])[1:])
for k in 'DOHLEWPCSTRKABF':
 for bias in ('0','32'):
    q=[a for a in r if a['k']==k and a['b']==bias]
    assert [int(a['i'])for a in q]==list(range(431))
    v={f:(max if f in 'top extra wpeak peak'.split() else sum)(int(a[f])for a in q)for f in list(q[0])[3:]}
    if k=='D'and bias=='0':
        assert (v['wlo'],v['whi'],v['lo'],v['hi'],v['peak'])==(23460818,23530941,42481940,42547306,241283)
    print(k,bias,*v.values())
