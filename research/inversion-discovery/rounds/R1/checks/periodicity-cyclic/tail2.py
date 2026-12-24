# Long-period (d>512) tandem tail via an SA window: rows x, x+k (k<=W) with LCE = min lcp(x+1..x+k)
# and d = |sa[x+k]-sa[x]|, 512 < d <= LCE  => tandem of period d; destinations [lo+d, lo+LCE).
# Counts copyable bytes and Open visits wholly inside (any length). Window misses pairs > W rows apart.
import sys; sys.path.insert(0,'/home/user/mibz2/research/inversion-discovery/tools'); import blocks as B
import numpy as np
W=int(sys.argv[1])
for i in [int(x) for x in sys.argv[2:]]:
    b=B.load(i); n=b.n; sa=b.sa.astype(np.int64); lcp=b.lcp.astype(np.int64)
    lce=np.full(n, 1<<40, np.int64); S=[];E=[]; pairs=0
    for k in range(1,W+1):
        lce=np.minimum(lce[:n-k+1][:-1] if False else lce[:n-k], lcp[k:])  # lce[x]=min lcp[x+1..x+k]
        d=np.abs(sa[k:]-sa[:n-k]); hit=(d>512)&(d<=lce)
        if hit.any():
            lo=np.minimum(sa[k:],sa[:n-k])[hit]; dd=d[hit]; L=lce[hit]
            s=lo+dd; e=np.minimum(lo+L,n); ok=s<e; S.append(s[ok]);E.append(e[ok]); pairs+=int(ok.sum())
        if lce.max()<=512:
            print("  exhaustive: all LCE<=512 beyond k =",k); break
    acc=np.zeros(n+1,np.int64)
    if S:
        np.add.at(acc,np.concatenate(S),1); np.add.at(acc,np.concatenate(E),-1)
    cov=np.cumsum(acc[:n])>0
    mask=b.open_retained(); rows,times,lens=b.tour(mask)
    P=np.concatenate(([0],np.cumsum(cov))); full=(P[times+lens]-P[times])==lens
    print(i,'W',W,'pairs',pairs,'copyable_B',int(cov.sum()),'visits_inside',int(full.sum()),'m',len(rows)); sys.stdout.flush()
