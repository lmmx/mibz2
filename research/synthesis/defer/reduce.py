import csv,sys
s=[{k:int(v) for k,v in r.items()} for r in csv.DictReader(open(sys.argv[1]))]
assert len(s)==431*9
for i in range(3):
    base=[]
    for j in range(3):
        x=[r for r in s if r['mode']==i and r['route']==j]
        assert len(x)==431 and set(r['block'] for r in x)==set(range(431))
        if j:
            for a,b in zip(base,x):
                assert all(a[f]==b[f] for f in a if f not in ('route','pending'))
                if j==1:assert a['pending']==b['pending']
        else:base=x
    def count(k):return sum(r[k] for r in base)
    def high(k):return max(r[k] for r in base)
    assert all(r['depth']<=r['full_depth'] and r['pending']<=2*r['long'] for r in base)
    old=count('fresh')+count('copies')
    new=count('request')+count('product')
    print('order',i)
    print('replaced',count('fresh'),'+',count('copies')-count('request'),'by',count('product'),'products across',count('range'),'nonempty ranges',count('literal'),'literal bytes')
    print('all',old,'to',new,'ratio',round(new/old,5),'immediate long',count('request'),'ends',count('path'),'long definitions',count('long'))
    print('max event queue',high('pending'),'long depth',high('depth'),'vs',high('full_depth'),'longest range',high('peak'))
    print('peak event bytes, link/stream snapshot bytes',max(4*r['end']+16*r['depth']+4*r['pending'] for r in base),max(4*r['end']+16*r['depth'] for r in base))
