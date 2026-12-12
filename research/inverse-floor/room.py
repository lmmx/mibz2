from collections import Counter
from tolls import read
from service_model import jobs
def verify():
    a=read('room');r=read('reflect')[12::26]
    assert len(a)==len(r)==431
    s=Counter()
    for b,z in zip(a,r):
        assert b['n']==z['n'] and b['i']==z['i']
        assert b['initial']==z['k'] and b['k']==b['initial']+b['add']
        assert b['bytes']==8+64*((b['n']+15)//16)
        assert b['active']==sum(b[c] for c in 'mdep')
        assert b['k']==sum(b[c+'k'] for c in 'mdep')
        assert b['k']==b['one']+b['two']+b['three'] and b['n']==b['one']+2*b['two']+3*b['three']
        assert b['work']==4*b['k']+8*b['m1']+24*b['m2']
        assert z['work']<=b['work']<=z['work']+36*b['add']
        s.update(b)
    print('field x1 peak')
    for k in s:
        if k=='i':continue
        print(k,s[k],max(x[k] for x in a))
    assert s['decoded']==209700196 and s['n']==209706557
    print('active B',s['active']*64,'x4',s['active']*256,'dense x4',s['bytes']*4,'grant mask bytes x1',sum((b['n']+7)//8 for b in a))
    cycles=s['work']*4
    print('x4 ticks',cycles,'margin',4114314000-cycles,'ms',cycles/49050000,'ms if one extra tied cycle', (cycles+4*s['k'])/49050000)
    return a
if __name__=='__main__':
    records=verify()
    jobs(records,'repaired')
