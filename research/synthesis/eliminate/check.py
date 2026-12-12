import csv,sys
read=lambda f:list(csv.DictReader(open(f)))
b=read('costs.csv')
d=read(sys.argv[1])
assert len(b)==5172 and len(d)==1724
for k in 'HSLF':
 a=[{j:int(v)for j,v in x.items()if j!='k'} for x in d if x['k']==k]
 assert [x['i']for x in a]==list(range(431))
 ref=[x for x in b if x['order']==('H'if k=='F'else k)and int(x['fixed'])==(k=='F')]
 for x,y in zip(a,ref):
    assert x['live']==int(y['live']) and x['words']==int(y['words']) and x['period']==int(y['n'])
    assert all(x[r]==int(y[r])for r in ('join','tie'))
    assert x['join']==x['r']+x['hits'] and x['tie']==x['r']+x['both'] and x['words']==x['opens']+x['split']
    assert x['live']==x['contact']+x['extra']
 print(k,*[s+'='+str(sum(x[s]for x in a))for s in 'live contact extra chains rings hits split cyclic period'.split()],'single',sum(x['live']==1 for x in a))
