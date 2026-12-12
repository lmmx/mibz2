from tolls import read
s=read('frontiers')
assert len(s)==431
t={k:sum(v[k] for v in s) for k in s[0]}
for k,v in t.items():
    print(k,v,'%.7f'%(v/t['n']),max(w[k] for w in s))
print('differences propagated',t['moved'],'introduced',t['nz']-t['moved'])
