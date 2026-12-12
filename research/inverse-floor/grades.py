from collections import Counter
import csv
g={}
for d in csv.DictReader(open('grades.tsv'),delimiter='\t'):
    v=Counter({k:int(x) for k,x in d.items()})
    key=(v['width'],v['mode'])
    z=g.setdefault(key,[])
    assert v['i']==len(z)
    z.append(v)
print('w group groups pieces refs same variable requests bytes ratio_load ratio_program passing')
for (w,m),z in g.items():
    assert len(z)==431
    s=Counter()
    for x in z:s.update(x)
    assert s['n']==209700196 and s['refs']==1962331
    r=s['request']/s['n'];b=s['bytes']/s['n']
    if m==0 and w==8:print('n seed code gaps parent arcs equal maxDepth peak',*(s[k]for k in ['n','seed','code','gaps','parent','arcs','equal']),max(v['depth'] for v in z),max(v['peak'] for v in z))
    print(w,m,z[0]['groups'],*(s[k] for k in ['pieces','refs','same','variable','request','bytes']),round(r,6),round(b,6),r<=1.65 and b<=.25 and z[0]['groups']<=7)
