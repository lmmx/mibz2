from tolls import read
from densecut import rows
from collections import Counter
r=read('radius')
p=read('pricing')
wset=[1,2,3,4,5,6,7,8,12,16,32]
assert len(r)==len(wset)*431*3
print('stride | conditional minimum | variable observed | fixed phase0 | best phase | query count x1 variable and fixed | mean cycles retained')
for w in wset:
    s=[Counter() for _ in range(3)]
    bound=0
    for i in range(431):
        a,b,c=r[i*33+3*wset.index(w):][:3]
        for j,z in enumerate([a,b,c]):
            assert z['i']==i and z['kind']==j and z['w']==w and z['n']==p[i]['n']
            assert z['work']==4*z['count']+8*z['m1']+24*z['m2']
            assert z['count']>=z['n']//w
            assert z['work']*1024+p[i]['rent']>=z['sum']>=a['sum']
            if w==1:
                d=rows[i*3]
                assert (z['m1'],z['m2'])==(d['a'],d['b'])
            s[j].update(z)
        assert b['phase']==0 and a['phase']==w and c['phase']<w
        assert b['work']>=c['work'] and b['count']==(b['n']+w-1)//w
        bound+=max((a['sum']-p[i]['rent']+1023)//1024,4*(a['n']//w))
    print(w,*(round((4*x)/49050000,4) for x in [bound]+[z['work'] for z in s]),
          s[0]['count'],s[1]['count'],*(round(z['work']/z['count'],3) for z in s))
