import csv,sys
g={}
for row in csv.DictReader(open('cost.csv')):
    k=(row.pop('mode'),int(row.pop('lanes')),int(row.pop('bias')))
    group=g.setdefault(k,[])
    r={a:int(v)for a,v in row.items()}
    assert r['i']==len(group) and r['calls']==sum(r[f'a{j}']for j in range(5))
    assert r['wake']+r['a0']==r['calls']
    group.append(r)
for j,(k,L) in enumerate(sorted(g.items())):
    assert len(L)==431
    keys=[a for a in L[0]if a!='i']
    if j==0:print('policy lanes bias',*keys)
    print(*k,*[(max if f=='big'else sum)(l[f]for l in L)for f in keys])
v=0
for row in csv.DictReader(open('actual.csv')):
    k=(row.pop('mode'),int(row.pop('lanes')),int(row.pop('bias')))
    length=int(row.pop('length'))
    for tag,val in row.items():
        assert int(val)==g[k][int(row['i'])][tag],(row['i'],k,tag)
    v+=length
print('actual',v,'bytes checked')
