from collections import Counter
from tolls import read
from service_model import jobs
def verify():
    a=read('carrier')
    r=read('room')
    assert len(a)==len(r)==431
    s=Counter()
    for b,z in zip(a,r):
        assert b['n']==z['n'] and b['i']==z['i']
        assert b['k']==z['k'] and b['decoded']==z['decoded']
        assert b['lines']==(b['n']+15)//16+b['splits']<=65536
        assert b['active']==z['active']+b['splits']
        assert b['k']==b['mono']+b['multi']+b['rle']
        assert b['work']==4*b['k']+8*b['m1']+24*b['m2']
        for k in ['m1','m2']:
            assert z[k]<=b[k]<=z[k]+b['moved']
        s.update(b)
    print('field x1 peak')
    for k in s:
        if k=='i':continue
        print(k,s[k],max(x[k] for x in a))
    print('service x4 ms',s['work']*4/49050000,'margin cy',4114314000-4*s['work'])
    print('active bytes x1',s['active']*64,'dense with length, lines and start',s['lines']*64+12*431)
    return a
if __name__=='__main__':jobs(verify(),'split')
