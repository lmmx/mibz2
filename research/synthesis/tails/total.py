import csv,sys
def numbers(p):
    return {(int(i['i']),i['k']):{f:int(v)for f,v in i.items()if f not in ('i','k')}for i in csv.DictReader(open(p))}
ref=numbers('../addresses/actual.csv')
for p in (sys.argv[1:] or ['actual.csv']):
    a=numbers(p)
    assert a and set(a)<=set(ref)
    for (i,k),v in a.items():
        for f in set(v)&set(ref[i,k]):
            assert v[f]==ref[i,k][f],(i,k,f,v[f],ref[i,k][f])
        assert v['hits']==v['skip']+v['surprise']+v['delegated']-v['duplicate']
        assert v['fresh']+v['fast']+v['test']+v['slot']+v['zoom']==v['ask']
        assert v['fastwide']==v['fast']+v['freshwide']
    for k in 'JIRM':
        l=[v for (i,t),v in a.items() if t==k]
        if not l:continue
        print(k,len(l),'blocks')
        for f in l[0]:
            print(f,(max if f in ('depth','size','peakDelay')else sum)(v[f]for v in l))
