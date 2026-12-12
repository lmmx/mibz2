import csv
from collections import Counter
from fractions import Fraction
with open('densecut.tsv') as f:
    rows=[Counter({k:int(v) for k,v in r.items()}) for r in csv.DictReader(f,delimiter='\t')]
assert len(rows)==431*3
for i in range(431):
    a,b,c=rows[3*i:3*i+3]
    assert all(x['i']==i and x['mode']==k for k,x in enumerate([a,b,c]))
    for col in ['a','a2','b','b2']:
        assert a[col]==c[col] and abs(a[col]-b[col])<=1
    assert all(x['y']<=x['x'] and x['y2']<=x['x2'] for x in [a,b,c])
names=['forward','backward']
def solve(n,f,g,v,goal):
    l,m,h=v
    def pay(t):return l*(n-t)+(m-l)*max(0,f-t)+(h-m)*max(0,g-t)
    a,b=-1,n
    while a+1<b:
        t=(a+b)//2
        if pay(t)<=goal:b=t
        else:a=t
    assert pay(b)<=goal and (b==0 or pay(b-1)>goal)
    return pay(0),b
profiles=[('',(4,12,36),4905),('2',(4,10,24),5300)]
targets=[838800,441778,300000]
def counts(a,m):
    tag,v,hz=profiles[m]
    n,f,g,x,y=(4*a[key] for key in ('n','a'+tag,'b'+tag,'x'+tag,'y'+tag))
    assert n==838826228
    return tag,v,hz,n,f,g,x,y
if __name__=='__main__':
    with open('densecut_cost.tsv','w') as o:
        print('direction\tmodel\tk\tus10\tinitial\troom\tminimum\txy\tfx\tn',file=o)
        for mode in [0,1]:
            a=Counter()
            for r in rows[mode::3]:a.update(r)
            print(names[mode],'x1 n lines a a2 b b2 isolated x x2 y y2',*(a[key] for key in ('n','lines','a','a2','b','b2','x','x2','y','y2')))
            for m in range(2):
                tag,v,hz,n,f,g,x,y=counts(a,m)
                print('cycles',v,'MHz',hz,'x4 demands',n,'isolated last-level percent',round(y/n*100,3))
                print('k full serial ms | minimum arbitrary suppression % at 83.88 44.1778 30')
                for k in [5,7,9,10,18,20]:
                    opt=[]
                    for target in targets:
                        room=target*hz*k//10
                        c,t=solve(n,f,g,v,room)
                        print(mode,m,k,target,c,room,t,y,x,n,sep='\t',file=o)
                        opt.append(round(t*100/n,4))
                    print(k,round(float(Fraction(c,k*hz*1000)),3),*opt)
