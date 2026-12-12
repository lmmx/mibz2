from fractions import Fraction
from collections import Counter, defaultdict
import csv
from densecut import rows, counts, targets
def read(name):
    with open(name+'.tsv') as f:
        return [Counter({k:int(v) for k,v in a.items()}) for a in csv.DictReader(f,delimiter='\t')]
a=Counter()
for r in rows[::3]:a.update(r)
first=read('densecut_cost')
def evaluate(table, output):
    tolls=read(table)
    cuts=read('toll_cuts')
    dp={512:Counter(),576:Counter(),4096:Counter(),4672:Counter()}
    assert len(tolls)==431*4
    for row in tolls:
        i,c=row['i'],row['cap']
        assert row['miss']==rows[3*i][{512:'a',576:'a2',4096:'b',4672:'b2'}[c]]
        assert row['miss']>=row['d1']
        dp[c].update(row)
    def lower(c,s):
        tab=dp[c]
        return max([(0,0),(4*tab['miss']-s,1)]+[((4*tab['d'+str(t)]-s+t-1)//t,t) for t in range(2,9)])
    with open(output+'.tsv','w') as o:
        print('model\tk\tus10\trefresh\tdual\tfirst\tsecond\tfeasible\tn\tfloor\tceiling',file=o)
        for m in range(2):
            tag,v,hz,n,f,g,x,y=counts(a,m)
            A,B=([512,4096],[576,4672])[m]
            ix,iy=v[1]-v[0],v[2]-v[1]
            def value(s):
                z,d=lower(A,s);w,e=lower(B,s)
                return 4*(n-s)+ix*z+iy*w,d,e
            print('model',m,'toll lower d=1..8, first also exact d=1, x1')
            for C in (A,B):
                print(C,dp[C]['miss'],*(dp[C]['d'+str(i)] for i in range(1,9)))
            plans=defaultdict(lambda:[0,0])
            for r in cuts:
                if r['model']!=m:continue
                cnt=4*r['count'];length=r['n']
                ratio=Fraction(length*4+r['inner']*ix+r['outer']*iy,length)
                plans[ratio][0]+=cnt*length
                plans[ratio][1]=max(plans[ratio][1],length)
            initial=value(0)[0]
            assert sum(q[0] for q in plans.values())==n
            assert sum(key*q[0] for key,q in plans.items())==initial
            def witness(room):
                work=initial;s=0
                for ratio in sorted(plans,reverse=True):
                    total,gap=plans[ratio]
                    if work-total*ratio<=room:
                        # In any stable order within this price class,
                        # rounding up to the end of a chunk adds < gap.
                        need=Fraction(work-room,ratio)
                        take=min(total,-(-need.numerator//need.denominator)+gap-1)
                        return s+take,work-take*ratio
                    s+=total;work-=total*ratio
                raise AssertionError
            print('k target | free refresh | changes (%) lower upper | d in each | gap')
            for t in first:
                if t['direction'] or t['model']!=m:continue
                k,room,goal=t['k'],t['room'],t['us10']
                lo,hi=-1,n
                while lo+1<hi:
                    s=(lo+hi)//2
                    if value(s)[0]<=room:hi=s
                    else:lo=s
                assert value(hi-1)[0]>room>=value(hi)[0]
                good,rem=witness(room)
                assert good>=hi>=t['minimum'] and rem<=room
                price,xk,yk=value(hi)
                print(m,k,goal,t['minimum'],hi,xk,yk,good,n,price,room,sep='\t',file=o)
                print(k,goal/10000,*(round(q*100/n,5) for q in (t['minimum'],hi,good)),xk,yk,round(100*(good-hi)/n,4))
if __name__=='__main__':evaluate('tolls','toll_limits')
