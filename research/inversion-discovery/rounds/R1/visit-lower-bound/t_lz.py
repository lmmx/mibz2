import sys, time, numpy as np
sys.path.insert(0,'/home/user/mibz2/research/inversion-discovery/tools'); import blocks as B
sys.path.insert(0,'.'); import lz
b=B.load(1); t0=time.time()
out,P=lz.parse(b); t1=time.time()
print('parse s',round(t1-t0,1))
for v in 'AB':
    st,ln,src=out[v]; print(v,'z',len(st),'n/z',round(b.n/len(st),2),'fresh',int((src<0).sum()))
print('bad copies', lz.check(b,out))
# maximality on a sample: no earlier occurrence of length l+1
T=b.T; n=b.n; st,ln,src=out['A']; rng=np.random.default_rng(2); bad=0
for k in rng.choice(len(st),200,replace=False):
    s,l=int(st[k]),int(ln[k])
    if src[k]<0: l=0
    if s+l>=n: continue
    cand=np.flatnonzero(T[:s]==T[s])
    for q in range(1,l+1):
        if len(cand)==0: break
        c2=cand[cand+q<n]; cand=c2[T[c2+q]==T[s+q]]
    # cand = j<s matching l+1 chars
    if len(cand): bad+=1
print('non-maximal', bad, 'check s', round(time.time()-t1,1))
