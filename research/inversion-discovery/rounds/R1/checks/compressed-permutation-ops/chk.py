import sys; sys.path.insert(0,'/home/user/mibz2/research/inversion-discovery/tools')
import numpy as np, blocks as B
for i in map(int,sys.argv[1:]):
    b=B.load(i); n=b.n; sa=b.sa.astype(np.int64); lcp=b.lcp.astype(np.int64)
    R=np.flatnonzero(b.open_retained()); m=len(R); tR=sa[R]
    o=np.argsort(tR,kind='stable'); psiR=np.empty(m,np.int64); psiR[o]=np.roll(o,-1)
    l=(tR[psiR]-tR)%n; l[l==0]=n
    W=np.minimum.reduceat(np.append(lcp,0),R[:-1]+1)[:m-1]  # lcp between R[a],R[a+1]
    # check W: min lcp over rows R[a]+1..R[a+1]
    cont=(psiR[1:]==psiR[:-1]+1)&(l[1:]==l[:-1])&(W>=l[:-1])
    P1=m-cont.sum()
    tour_strict=1+np.sum(np.diff(o)!=1)
    isa=np.argsort(sa); isa_strict=1+np.sum(np.diff(isa)!=1)
    psi_strict=1+np.sum(np.diff(psiR)!=1)
    print(i,n,m,'P1/m=%.4f'%(P1/m),'psiR strict/m=%.4f'%(psi_strict/m),'tour strict m-%d'%(m-tour_strict),'isa strict n-%d'%(n-isa_strict),'psiR asc', 1+np.sum(np.diff(psiR)<0))
