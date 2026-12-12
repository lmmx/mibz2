import csv,sys
def read(name):return [{k:int(v)for k,v in x.items()}for x in csv.DictReader(open(name))]
d=read(sys.argv[1]);b=[x for x in read('balance.csv')if x['k']==1];p=read('../pull/result.csv')
assert len(d)==len(b)==len(p)==431
for i,(x,y,z) in enumerate(zip(d,b,p)):
    assert x['block']==i and x['slots']==y['wide'] and x['records']==y['answers']
    assert all(x[k]==z[k] for k in 'n live cuts words'.split())
    assert x['peak']==z['active'] and x['moves']==z['appends'] and x['spells']==z['appends']+z['copy']
for k in list(d[0])[1:]:print(k,sum(x[k]for x in d),max(x[k]for x in d))
