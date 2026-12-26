# checks the claimed table construction by halving against the greedy rule, on random and extreme code lengths (complete and incomplete)
import random
B=10
def canon(lens):
    c=0; code={}
    for n in range(1,21):
        for s,l in enumerate(lens):
            if l==n: code[s]=c; c+=1
        c<<=1
    return code
def greedy(lens,k,eob):
    code=canon(lens); first=[None]*1024
    for s,l in enumerate(lens):
        if l<=B:
            for u in range(1<<(B-l)):
                i=code[s]<<(B-l)|u
                if i<1024: first[i]=(s,l)
    out=[]
    for x in range(1024):
        used=0; y=[]; v=x
        while len(y)<k:
            i=(v<<used)&1023
            f=first[i]
            if f is None or f[0]==eob or used+f[1]>B: break
            y.append(f[0]); used+=f[1]
        out.append((tuple(y),used))
    return out,first
def halve(T,b): return T[::1<<(B-b)]
def build(lens,eob):
    code=canon(lens); E=((),0)
    _,first=greedy(lens,1,eob)
    E1=[E if f is None or f[0]==eob else ((f[0],),f[1]) for f in first]
    dem=lambda T,b:[e if e[1]<=b else E for e in T]
    E1b={b:dem(halve(E1,b),b) for b in range(0,B+1)}
    P=list(E1)
    for s,l in enumerate(lens):
        if l<=B and s!=eob:
            t=E1b[B-l]; off=code[s]<<(B-l)
            for u in range(1<<(B-l)):
                if off+u<1024: P[off+u]=((s,)+t[u][0],l+t[u][1])
    Pb={}
    for b in range(0,B+1):
        h=halve(P,b); Pb[b]=[e if e[1]<=b else E1b[b][i] for i,e in enumerate(h)]
    T=list(E1)
    for s,l in enumerate(lens):
        if l<=B and s!=eob:
            t=Pb[B-l]; off=code[s]<<(B-l)
            for u in range(1<<(B-l)):
                if off+u<1024: T[off+u]=((s,)+t[u][0],l+t[u][1])
    return T
random.seed(1); bad=0; n=0
def rnd(alpha,full):
    # lengths by splitting
    L=[0]
    while len(L)<alpha:
        i=random.randrange(len(L))
        if random.random()<.5: i=min(range(len(L)),key=lambda j:(L[j],random.random()))
        if L[i]>=20: continue
        L[i]+=1; L.append(L[i])
    if not full: L=[min(20,l+(random.random()<.1)) for l in L]
    random.shuffle(L); return L
for t in range(300):
    a=random.choice([3,5,20,70,102,200,258]); l=rnd(a,t%3!=0)
    if min(l)<1: continue
    g,_=greedy(l,3,a-1); h=build(l,a-1); n+=1
    if g!=h: bad+=1
print('tables',n,'different',bad)
