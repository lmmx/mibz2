from collections import Counter
from densecut import rows
from tolls import read
r=read('capacity')
assert len(r)==431*11
print('w | full m1 m2 | full cycles | x4 ms upper on independently priced lower certificates | exceeds 83.88')
for w in (1,2,3,4,5,6,7,8,12,16,32):
    t=Counter()
    for a in r:
        if a['w']!=w:continue
        d=rows[3*a['i']]
        assert a['n']==d['n'] and a['cycles']==4*a['n']+8*a['m1']+24*a['m2']
        if w==1:assert a['m1']==d['a'] and a['m2']==d['b']
        t.update(a)
    assert t['n']==209706557
    p=t['cycles']*4
    print(w,t['m1'],t['m2'],t['cycles'],round(p/(w*49050000),5),p>w*4114314000)
