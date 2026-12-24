# Independent checks for R7 cycle-certificate (build-free, small random columns only).
import random, itertools, json
def lf(L):
    n=len(L); cnt={}; C={}; s=0
    for c in sorted(set(L)): C[c]=s; s+=L.count(c)
    out=[0]*n; seen={}
    for i,c in enumerate(L): out[i]=C[c]+seen.get(c,0); seen[c]=seen.get(c,0)+1
    return out
def cycles(P):
    n=len(P); v=[0]*n; k=0
    for i in range(n):
        if not v[i]:
            k+=1; j=i
            while not v[j]: v[j]=1; j=P[j]
    return k
def inv(s): return sum(1 for i in range(len(s)) for j in range(i+1,len(s)) if s[i]>s[j])
random.seed(7); res={'m1_fail':0,'m1_tests':0,'parity_fail':0,'parity_tests':0,'tcert_fail':0,'tcert_tests':0}
for _ in range(4000):
    n=random.randint(2,40); a=random.randint(2,4)
    L=[random.randrange(a) for _ in range(n)]
    P=lf(L); c=cycles(P)
    # parity identity: inv(L) == n - c mod 2 (sign of LF equals sign of psi)
    res['parity_tests']+=1
    if (inv(L)-(n-c))%2: res['parity_fail']+=1
    # M1: swap at a boundary -> LF' = LF o (i i+1), cycle count changes by +-1
    bs=[i for i in range(n-1) if L[i]!=L[i+1]]
    if bs:
        i=random.choice(bs); L2=L[:]; L2[i],L2[i+1]=L2[i+1],L2[i]; P2=lf(L2)
        Q=P[:]; Q[i],Q[i+1]=P[i+1],P[i]
        res['m1_tests']+=1
        if P2!=Q or abs(cycles(P2)-c)!=1: res['m1_fail']+=1
    # full time-assignment certificate: t: rows->Z_n with t(psi x)=t(x)+1 mod n for all x  <=> single n-cycle.
    psi=[0]*n
    for i,v in enumerate(P): psi[v]=i
    # adversary: any t; take t from walk of p's cycle and arbitrary elsewhere; accept iff relation holds everywhere
    p=random.randrange(n); t=[random.randrange(n) for _ in range(n)]; x=p
    for k in range(n):
        t[x]=k; x=psi[x]
        if x==p: break
    acc=all(t[psi[y]]==(t[y]+1)%n for y in range(n))
    res['tcert_tests']+=1
    if acc!=(c==1): res['tcert_fail']+=1
print(json.dumps(res))
# price of the full-t check (exact, outside the note's classes): n stream of 2 x 3-byte t values + r piece starts
n=209_697_662; r=15_141_602
print('target ns/run', 3e6/r)
print('full-t stream floor ms (seq_read_l1l2 0.006/B x 6B x n)', n*6*0.006/1e6)
print('full-t piece starts ms (MLP_L1 0.67 / MLP_L2 1.33)', r*0.67/1e6, r*1.33/1e6)
print('t materialisation stores ms (0.017/B x 3B x n)', n*3*0.017/1e6)
print('H floor ms chase_k4 0.45 x (r-1)', (r-1)*0.45/1e6, ' at cmp8 0.175', (r-1)*0.175/1e6)
print('Open split no spelling floors', (755021*7.79+2668970*5.33+827858*5.92+26567581*(0.215+0.933))/1e6)
