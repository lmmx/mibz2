#!/usr/bin/env python3
"""R6 completeness-audit: brute-force checks of grammar_sizes.py on small strings (CDAWG counts vs cyclic maximal
repeat enumeration; recompression rules expand back to the input).  Usage: python3 check_small.py > check.txt"""
import sys, numpy as np, random
sys.path.insert(0, __import__('os').path.dirname(__import__('os').path.abspath(__file__)))
import grammar_sizes as G
def rot_data(s):
    n=len(s); ss=s+s
    rows=sorted(range(n), key=lambda i: ss[i:i+n])
    L=np.array([ord(ss[i+n-1]) for i in rows],np.uint8)
    lcp=np.zeros(n,np.int64)
    for k in range(1,n):
        a,b=ss[rows[k-1]:rows[k-1]+n], ss[rows[k]:rows[k]+n]
        l=0
        while l<n and a[l]==b[l]: l+=1
        lcp[k]=l
    return L,lcp
def brute(s):
    n=len(s); ss=s+s+s
    occ={}
    for i in range(n):
        for l in range(0,n):
            w=ss[i+1:i+1+l]  # substring starting at i+1 of length l
            occ.setdefault(w,set()).add((ss[i], ss[i+1+l]))
    e=0; nodes=0
    for w,ext in occ.items():
        lefts={x for x,_ in ext}; rights={y for _,y in ext}
        if len(rights)>=2 and len(lefts)>=2:
            nodes+=1; e+=len(rights)
    return nodes,e
random.seed(1)
for trial in range(30):
    n=random.randint(5,40)
    alph=random.choice(['ab','abc','abcd'])
    if trial%3==0:
        base=''.join(random.choice(alph) for _ in range(random.randint(2,6)))
        s=(base*20)[:n]; s=s[:-1]+random.choice(alph)
    else:
        s=''.join(random.choice(alph) for _ in range(n))
    # skip periodic
    if any(n%p==0 and s==s[:p]*(n//p) for p in range(1,n)): continue
    L,lcp=rot_data(s)
    c=G.cdawg_counts(L,lcp)
    bn,be=brute(s)
    ok=(c['mr_nodes']==bn and c['e']==be)
    if not ok: print('MISMATCH',s,c,bn,be)
print('cdawg test done')
# recompression expansion test
def recompress_rules(T, seed, K=4):
    rng=np.random.default_rng(seed); s=T.astype(np.int64); nxt=256; R={}
    while len(s)>1:
        h=np.ones(len(s),bool); h[1:]=s[1:]!=s[:-1]; st=np.flatnonzero(h); ln=np.diff(np.append(st,len(s)))
        if (ln>1).any():
            sym=s[st]; mk=ln>1; keys=sym[mk]*(1<<21)+ln[mk]; u,inv=np.unique(keys,return_inverse=True)
            for j,kk in enumerate(u): R[nxt+j]=('run',int(kk>>21),int(kk&((1<<21)-1)))
            sym=sym.copy(); sym[mk]=nxt+inv; nxt+=len(u); s=sym
        if len(s)<=1: break
        best=None
        for _ in range(K):
            side=rng.integers(0,2,size=nxt,dtype=np.int8); a,b=side[s[:-1]],side[s[1:]]
            for d in (0,1):
                isp=(a==d)&(b==1-d); c=int(isp.sum())
                if best is None or c>best[0]: best=(c,isp)
        pos=np.flatnonzero(best[1])
        if len(pos):
            keys=s[pos]*nxt+s[pos+1]; u,inv=np.unique(keys,return_inverse=True)
            for j,kk in enumerate(u): R[nxt+j]=('pair',int(kk//nxt),int(kk%nxt))
            s2=s.copy(); s2[pos]=nxt+inv; nxt+=len(u); keep=np.ones(len(s),bool); keep[pos+1]=False; s=s2[keep]
    return R,s
def expand(R,x):
    if x<256: return bytes([x])
    t=R[x]
    if t[0]=='run': return expand(R,t[1])*t[2]
    return expand(R,t[1])+expand(R,t[2])
for trial in range(20):
    n=random.randint(1,300)
    T=np.frombuffer(bytes(random.choice(b'aab c') for _ in range(n)),np.uint8)
    R,s=recompress_rules(T,trial)
    out=b''.join(expand(R,int(x)) for x in s)
    g,_,_=G.recompress(T,trial)
    assert out==T.tobytes(), trial
    assert g==len(R), (g,len(R))
print('recompression test ok')
