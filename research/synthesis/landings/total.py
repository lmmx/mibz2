import csv,sys
def numbers(p):
    return {(int(i['i']),i['k']):{f:int(v)for f,v in i.items()if f not in ('i','k')}for i in csv.DictReader(open(p))}
ref=numbers('../addresses/actual.csv')
a=numbers(sys.argv[1] if len(sys.argv)>1 else 'actual.csv')
assert a and set(a)<=set(ref)
for (i,k),v in a.items():
    for f in set(v)&set(ref[i,k]):
        assert v[f]==ref[i,k][f],(i,k,f)
    assert v['wide']==v['lookup'] and v['ask']+1==v['calls'] and v['hits']==v['entered']
    assert v['mix']+v['full']+v['branches']==v['chunks']
    assert v['split']+v['r']==v['pieces']
for k in 'JIRM':
    l=[v for (i,t),v in a.items() if t==k]
    if not l:continue
    print(k,len(l),'blocks')
    for f in l[0]:
        print(f,(max if f in ('depth','maxdeep','peakDelay')else sum)(v[f]for v in l))
