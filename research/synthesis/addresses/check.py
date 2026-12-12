import csv
def read(f):
 return {(int(r['i']),r['k']):{k:int(v) for k,v in r.items() if k not in ('i','k')}for r in csv.DictReader(open(f))}
a=read('actual.csv');r=read('s.csv')
assert a.keys()==r.keys() and len(a)==431*4
for k,x in a.items():
 y=r[k]
 for u,v in [('n','n'),('r','r'),('calls','calls'),('issued','good'),('hits','copies'),('bytes','bytes')]:
    assert x[u]==y[v],(k,u,v,x[u],y[v])
 assert x['stored']==y['wide']-y['wide1']
 assert x['push']+y['singleton']==y['fresh']+y['literals']
 assert x['stored']-x['delay']+x['released']==x['issued']
 assert x['lookup']==y['calls']-y['singleton']
 assert x['peak']<=x['issued']
print('k',*list(a[0,'J']))
for k in 'JIRM':
 print(k,*[(max if f in ('depth','peak','peakDelay') else sum)(a[i,k][f]for i in range(431))for f in a[0,k]])
