import csv
from collections import Counter
a={};g={}
for v in csv.DictReader(open('late.tsv'),delimiter='\t'):
    i=int(v.pop('i'));label=v.pop('key')
    h=Counter({k:int(x) for k,x in v.items()})
    h.update({'fresh':(h['a']+31)//32,'lines_a':(h['a']+63)//64,
        'both':int(h['a']!=h['b']), 'affected':int(h['bytes']>0)})
    if label not in a:a[label]=Counter()
    a[label].update(h)
    g.setdefault(i,{})[label]=h
assert len(g)==431 and all(len(c)==4 for c in g.values())
assert a['output']['bytes']==183717548
a['program']=a['ops']+a['pool']+a['marks']
assert a['program']['a']==(301331820-165504)//4
for label,h in a.items():
    print(label,*(k+'='+str(h[k]) for k in ['a','b','common','bytes','entries','lines','fixed','stores','fresh','lines_a','both','affected']))
    print('  changed %.6f lines %.6f stores %.6f over fresh'%(h['bytes']/h['a'],h['lines']/h['lines_a'],h['stores']/h['fresh']))
for n in ['ops','pool','marks','output']:
    keys=[h[n] for h in g.values() if h['output']['bytes']]
    print('max size change',n,max(abs(h['a']-h['b']) for h in keys))
