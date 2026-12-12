"""Exact integer bounds for the group-revealing computation, no time estimates."""
import collections,csv,itertools
from fractions import Fraction
types='run code selector line'.split()
d=[tuple(map(int,s.split())) for s in open('toll.tsv')]
write=open('toll-bounds.tsv','w')
print('type fraction min_edges min_dual max_paid units width fee',file=write,sep='\t')
for t,label in enumerate(types):
    hist=[(w,n,gain) for j,k,w,n,gain in d if j==t and k==0 and w]
    hist.sort(reverse=True)
    gaps={p:s for j,k,p,s,D in d if j==t and k==1}
    a=[(p,s,D) for j,k,p,s,D in d if j==t and k==1]
    [(budget,n,b)]=[(u,n,b) for j,k,u,n,b in d if j==t and k==2]
    pool=sum(u for w,u,g in hist)
    W=sum(g for w,u,g in hist)
    assert W==209704820 and sum(w*u for w,u,g in hist)==209706557-431 and b==32
    assert budget>=pool>0 and len(a)==46
    assert all(0<=v<=W*D for p,v,D in a)
    K=E=M=0
    for w,u,g in hist:
        K+=u; E+=w*u;M+=g
        assert M*(b-1)<=b*E
        assert all(M*D<=v+p*K for p,v,D in a)
    print(label,'units with edges',pool,'total',budget,'non-paying',budget-pool,'maxwidth',hist[0][0])
    print('desired   min_edges    min_cert   attained  last_width   dual_fee')
    for pr in (1,10,25,50,75,80,90,95,99,100):
        need=(W*pr+99)//100
        best,fee=max(((need*D-v+p-1)//p,Fraction(p,D)) for p,v,D in a)
        simple=K=M=E=0
        for w,u,g in hist:
            if E*b<need*(b-1):
                x=(need*(b-1)+b-1)//b
                simple+=min(u,(x-E+w-1)//w);E+=w*u
            K+=u;M+=g
            if M>=need:break
        assert max(best,simple)<=K<=pool
        print(f'{pr:3d} {simple/pool:12.6f} {best/pool:12.6f} {K/pool:10.6f} {w:10} {float(fee):10.2f}')
        print(label,pr,simple,best,K,pool,w,fee,file=write,sep='\t')
    print('paid  actual_low  actual_high  upper  price')
    for pr in (10,25,50,60,75,90,95,99):
        allow=pr*pool//100
        bound,fee=min((Fraction(v+p*allow,D),Fraction(p,D)) for p,v,D in a)
        K=M=E=0
        for w,u,g in hist:
            E+=min(allow-K,u)*w
            if K+u>allow:break
            K+=u;M+=g
        bound=min(bound,Fraction(E*b,b-1),W)
        assert M<=bound
        print(f'{pr:3d} {M/W:10.5f} {(M+g)/W:10.5f} {float(bound/W):10.5f} {float(fee):12.2f}')
write.close()
