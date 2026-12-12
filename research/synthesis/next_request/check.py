import csv
read=lambda f:[{k:int(v)for k,v in row.items()}for row in csv.DictReader(open(f))]
a=read('seek.csv');b=read('donor.csv');ref=read('order.csv')
assert len(a)==len(b)==len(ref)==431
for x,y,z in zip(a,b,ref):
 assert all(x[j]==z[j]for j in z) and x['i']==y['i']
 assert y['direct']==x['r'] and x['work']==x['writing']+x['detach']+x['still']
 assert x['splices']==x['r']+y['apart']+y['left']+y['right']==x['r']+y['atom']+y['pair']+y['triple']
 assert y['used']==y['pair']+y['triple'] and y['copies']==y['reuse']+y['used']
 assert y['copies']==x['splices']-x['r']+y['reuse']-y['atom']
for r in [a,b]:
 for k in r[0]:
    if k!='i':print(k,sum(x[k]for x in r),max(x[k]for x in r))
