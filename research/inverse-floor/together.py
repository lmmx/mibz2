"""CM3 integral calculations. Upper assignments can be replayed from
the selected local dual trial, using its price and retained hashes."""
from fractions import Fraction
from collections import Counter
from densecut import rows
from tolls import read
def evaluate(table,outname):
    src=read(table)
    profiles=[{} for _ in range(431)]
    dual=Counter()
    hist=Counter()
    n,full=0,0
    for i,p in enumerate(profiles):
        a=rows[3*i]
        w=a['n']*4+a['a']*8+a['b']*24
        p[0]=(0,w);p[-1]=(a['n'],0)
        n+=a['n']*4;full+=w*4
    for a in src:
        i=a['i'];d=a['lambda'];w=a['work'];s=a['cut']
        p=profiles[i]
        assert a['n']==p[-1][0] and d not in p
        assert w==4*(a['n']-s)+8*a['m1']+24*a['m2']
        assert a['dual']<=1024*(w+d*s)
        p[d]=(s,w)
        dual[d]+=4*a['dual']
        hist[a['pass']]+=1
    print('number of passes giving best certificate',sorted(hist.items()))
    for d in sorted(dual):
        z=[(p[d][0],p[d][1]) for p in profiles]
        e,w=map(lambda x:4*sum(x),zip(*z))
        gap=(w+e*d-dual[d]/1024)
        print('penalty',d,'cut',round(100*e/n,4),'service at k=10',round(w/49050000,3),'ms certificate gap',round(gap/n,4),'cycles/position')
    edges=[]
    for i,p in enumerate(profiles):
        h=[]
        for s,w,d in sorted((s,w,d) for d,(s,w) in p.items()):
            if h and (h[-1][0]==s or h[-1][1]<=w):continue
            while len(h)>1:
                a,b,_=h[-1]
                c,e,_=h[-2]
                if (b-w)*(a-c)<(e-b)*(s-a):break
                h.pop()
            h.append((s,w,d))
        assert h[0][:2]==p[0] and h[-1][:2]==p[-1]
        for m,((s,w,d),(t,v,f)) in enumerate(zip(h,h[1:])):
            score=Fraction(w-v,t-s)
            for q in range(4):edges.append((-score,q,i,m,d,f))
    edges.sort()
    def witness(budget):
        choices=[[0]*len(profiles) for _ in range(4)]
        z=full;erase=0
        for _,q,i,_,d,f in edges:
            if z<=budget:break
            p=profiles[i]
            assert p[d]==p[choices[q][i]]
            choices[q][i]=f
            erase+=p[f][0]-p[d][0];z+=p[f][1]-p[d][1]
        assert sum(p[d][1] for c in choices for p,d in zip(profiles,c))==z<=budget
        assert sum(p[d][0] for c in choices for p,d in zip(profiles,c))==erase
        return erase,z,choices
    print('k ms CM3 cut lower upper % lambda | best CM2+3 lower upper and gap (points)')
    with open(outname+'.tsv','w') as o,open(outname+'_choices.tsv','w') as a:
        print('k\tus10\troom\tlambda\tdual\tnew_lo\tnew_hi\twork\tlo\thi\tn',file=o)
        print('k\tus10\trep\tchoices',file=a)
        for old in read('toll_limits'):
            if old['model']:continue
            k,t,room=old['k'],old['us10'],old['ceiling']
            z,d=max((-((room*1024-score)//(1024*d)),d) for d,score in dual.items())
            u,w,path=witness(room)
            lo,hi=max(old['dual'],z),min(old['feasible'],u)
            assert lo<=hi
            print(k,t,room,d,dual[d],z,u,w,lo,hi,n,sep='\t',file=o)
            for j,c in enumerate(path):
                print(k,t,j,','.join(map(str,c)),sep='\t',file=a)
            print(k,t/1e4,round(100*z/n,5),round(100*u/n,5),d,'|',*(round(r*100/n,5) for r in (lo,hi,hi-lo)))
if __name__=='__main__':evaluate('together','together_limits')
