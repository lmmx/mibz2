import csv
def read(file):
    return [{k:int(v) if '.' not in v else float(v) for k,v in u.items()} for u in csv.DictReader(open(file+'.csv'))]
for file in ['census','paths','linear','search','verified','actual']:
    a=read(file)
    assert [r['block'] for r in a]==list(range(431))
    print(file)
    for k in list(a[0])[1:]:
        z=[v[k] for v in a]
        print(k,sum(z),max(z),sum(x>0 for x in z))
    if file=='actual':
        for r,c in zip(a,read('verified')):
            assert r['paid']==c['exact']==4*r['links']+8*r['labels']+r['bank']
        print('improve',sum(r['closed']>r['paid'] for r in a))
