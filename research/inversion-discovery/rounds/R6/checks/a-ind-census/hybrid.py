"""Check: escape 'stop early, traverse residual needed rows' -- per overlay cell histogram of needed rows k
(target R = H u Tails: needed = neither head nor tail). Hybrid heuristic LB: sum_cells min(step, visit*k).
Also independent N2/N2T recount (cell = maximal interval with constant (run, Fpiece) ids)."""
import sys, json, numpy as np
sys.path.insert(0,'/home/user/mibz2/research/inversion-discovery/tools'); import blocks as B
STEP, VIS = 4.91, 1.15
for i in map(int, sys.argv[1:]):
    b=B.load(i); n=b.n; L=b.L
    H=np.zeros(n,bool); H[0]=True; H[1:]=L[1:]!=L[:-1]
    lf=b.lf(); heads=np.flatnonzero(H); r=len(heads)
    A=np.zeros(n,bool); A[lf[heads]]=True
    st,ln,_=b.runs(); T=np.zeros(n,bool); T[st+ln-1]=True
    run=np.cumsum(H); fp=np.cumsum(A)
    key=run.astype(np.int64)*(r+2)+fp
    cs=np.flatnonzero(np.r_[True,key[1:]!=key[:-1]]); ce=np.r_[cs[1:],n]
    def cnt(mask):
        p=np.r_[0,np.cumsum(mask)]; return p[ce]-p[cs]
    kH=cnt(~H); kR=cnt(~H&~T)
    N2=int((kH>0).sum()); N2T=int((kR>0).sum())
    k=kR[kR>0]; hist={str(j):int((k==j).sum()) for j in range(1,6)}; hist['6+']=int((k>=6).sum())
    lbR=np.minimum(STEP,VIS*k).sum()/1e6; full=STEP*len(k)/1e6
    kh=kH[kH>0]; lbH=np.minimum(STEP,VIS*kh).sum()/1e6
    print(json.dumps(dict(block=i,n=n,r=r,N2=N2,N2T=N2T,histR=hist,hyb_ms_R=round(lbR,4),step_ms_R=round(full,4),
          hyb_ms_H=round(lbH,4),step_ms_H=round(STEP*len(kh)/1e6,4))),flush=True)
