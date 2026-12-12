import csv
a={(int(x['i']),x['k']):x for x in csv.DictReader(open('p.csv'))}
b=list(csv.DictReader(open('v.csv')))
print('k landing fresh calls copy bytes stored single fill over depth long coverage max')
for k in 'JIM':
 for t in '01':
    v=[{f:int(u)for f,u in r.items()if f!='k'}for r in b if r['k']==k and r['t']==t]
    assert [x['i']for x in v]==list(range(431))
    for x in v:
        assert x['fresh']+x['copy']==x['calls'] and x['fresh']+x['bytes']==x['n']
        if not x['t']:
            y=a[x['i'],k]
            for f in ['n','r','fresh','calls']:assert x[f]==int(y[f])
    print(k,t,*(sum(x[g]for x in v) for g in 'fresh calls copy bytes stored single fill over'.split()),max(x['depth']for x in v),*(sum(x[g]for x in v) for g in ('long','coverage')),max(x['max']for x in v))
