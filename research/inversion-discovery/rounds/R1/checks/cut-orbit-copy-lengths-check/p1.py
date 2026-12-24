import sys; sys.path.insert(0,'/home/user/mibz2/research/inversion-discovery/tools')
import numpy as np, blocks as B
for i in map(int, sys.argv[1:]):
    b=B.load(i); mask=b.open_retained(); rows=np.flatnonzero(mask); m=len(rows)
    rank=np.full(b.n,-1,np.int64); rank[rows]=np.arange(m)
    t=b.sa[rows].astype(np.int64)                 # time of each R-rank
    o=np.argsort(t,kind='stable'); tt=t[o]
    nxt_t=np.empty(m,np.int64); nxt_t[o]=np.append(tt[1:],tt[0]+b.n)  # next retained time (cyclic)
    ln=nxt_t-t
    piR=np.empty(m,np.int64); piR[o]=np.roll(o,-1)
    # word hash: prefix hash over T doubled
    T2=np.concatenate([b.T,b.T]).astype(np.uint64)
    P=np.uint64(1000003); pw=np.ones(2*b.n+1,np.uint64); pw[1:]=np.cumprod(np.full(2*b.n,P,np.uint64))
    H=np.zeros(2*b.n+1,np.uint64)
    # H[k]=sum T2[j]*P^(k-1-j): compute via cumulative with powers: use H[k]=sum T2[j]*P^-j? avoid inverse: G[k]=sum_{j<k} T2[j]*pw[j]
    G=np.zeros(2*b.n+1,np.uint64); G[1:]=np.cumsum(T2*pw[:-1])
    # hash of [s,e) normalized: (G[e]-G[s]) compare across s via multiply by pw[maxshift-s]
    def hh(s,e): return (G[e]-G[s])*pw[2*b.n-s]
    h=hh(t,t+ln)
    tw=(ln[:-1]==ln[1:])&(h[:-1]==h[1:])&(piR[1:]==piR[:-1]+1)
    P1=int((~tw).sum())+1
    # runs of L_R (retained subcolumn) and thin runs
    LR=b.L[rows]; runsLR=1+int((LR[1:]!=LR[:-1]).sum())
    st,l,_=b.runs(); thin=int((l<=16).sum())
    # row-adjacency of twins
    adj=int((tw&(rows[1:]==rows[:-1]+1)).sum())
    print(i,'m',m,'P1',P1,round(P1/m,4),'twins',int(tw.sum()),'rowadj',adj,'runsLR',runsLR,'thin',thin)
