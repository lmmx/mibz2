import numpy as np, math
R='/home/user/mibz2/target/cfe-wave3/rates/'
def load(f):
    D={}
    for l in open(R+f'count-{f}.txt'):
        c=l.split()
        if c[0]!='B':
            v=[int(x) for x in c[2:]]
            D.setdefault(int(c[1]),[]).append((v[1],v[7],v[8],v[14]))  # symbols quads lit strips
    return D
def turnsim(bl,choose,lead_ok,cap=1e9):
    """returns woven turns*16 lits, woven quads, lits, quads, solo stretches, mode changes"""
    Q=[b[1] for b in bl]; D=[b[2] for b in bl]
    cum=np.cumsum([0]+Q); total=cum[-1]
    P=cum[1]; wl=wq=0; ex=0; ch=0; last=None
    for k in range(len(bl)):
        # literals of batch k; lookups must have passed its end (and 2 quads for the reads past it)
        need=min(total,cum[k+1]+1)
        if P<need: P=need; ex+=1
        n=math.ceil(D[k]/16)
        lead=P-cum[k+1]
        q=choose(k,Q,D,lead)
        if q!=last: ch+=1; last=q
        room=total-P if lead_ok else max(0,cum[min(k+2,len(cum)-1)]-P)
        w=min(n,int(room//q)) if q else 0
        P+=w*q; wq+=w*q; wl+=min(w*16,D[k])
        if w<n: ex+=1
    return wl,wq,sum(D),total,ex,ch
def fixed(q): return lambda k,Q,D,lead:q
def adapt(S):
    def f(k,Q,D,lead):
        if k==0: return S[len(S)//2]
        # quads wanted for each turn by the batch before
        r=Q[k-1]/max(1,math.ceil(D[k-1]/16))
        return min(S,key=lambda q:abs(q-r))
    return f
def steer(S):
    # the backlog steers: lead in quads beyond one batch -> fewer quads a turn
    def f(k,Q,D,lead):
        if k==0: return S[len(S)//2]
        # turns this batch has are known (literals counted by structure); quads wanted: those of a batch less the lead
        n=max(1,math.ceil(D[k]/16)); want=max(0,(sum(Q[max(0,k-3):k+1])/len(Q[max(0,k-3):k+1])-lead))/n
        return min(S,key=lambda q:abs(q-want))
    return f
def free(k,Q,D,lead): 
    n=max(1,math.ceil(D[k]/16)); nx=Q[k+1] if k+1<len(Q) else 0
    return max(0.01,nx/n)
for f,name in (('w','Wikidata'),('h','h06')):
    bl=load(f)
    print(name)
    for pn,ch,ld in [('fixed 12:16, locked to the batch',fixed(3),0),('fixed 12:16, lookups may run ahead',fixed(3),1),('fixed 8:16, locked',fixed(2),0),('fixed 16:16, locked',fixed(4),0),
        ('{8,12}:16 by batch before, locked',adapt([2,3]),0),('{8,12,16}:16 by batch before, locked',adapt([2,3,4]),0),('{12,16}:16 by batch before, locked',adapt([3,4]),0),
        ('{8,12,16}:16 by batch before, ahead',adapt([2,3,4]),1),('{8,12}:16 steered by the lead',steer([2,3]),1),('{8,12,16}:16 steered by the lead',steer([2,3,4]),1),('free ratio, locked',free,0)]:
        r=np.array([turnsim(b,ch,ld) for b in bl.values()],float)
        s=r.sum(0); per=r[:,0]/r[:,2]; pq=r[:,1]/r[:,3]
        print(f'  {pn:42s} literals {s[0]/s[2]:.3f} (blocks 5/50/95 {np.percentile(per,5):.2f} {np.percentile(per,50):.2f} {np.percentile(per,95):.2f})  lookups {s[1]/s[3]:.3f} ({np.percentile(pq,5):.2f} {np.percentile(pq,50):.2f} {np.percentile(pq,95):.2f}) solo stretches a block {r[:,4].mean():.1f} changes {r[:,5].mean():.1f}')
    # structure at one step a turn of h quads, strips one a quad
    for h,sq in ((1,1),(2,1),(3,1),(4,1),(2,2)):
        tot=[];tq=0;ws=0;wt=0;S=0;N=0;left=0
        for b in bl.values():
            for k in range(1,len(b)):
                q=b[k][1]; st=64*b[k-1][0]/2048; n=b[k-1][3] if False else (b[k-2][3] if k>1 else 0)
                a=min(q,st*h); ws+=a/h; q2=q-a; c=min(q2/sq,n); wt+=c; left+=q2-c*sq; S+=st; N+=n; tq+=q
        print(f'  structure a step in {h} quads, then strips one in {sq}: structure woven {ws/S:.3f}, strips woven {wt/N:.3f}, quads left alone {left/tq:.3f}')
