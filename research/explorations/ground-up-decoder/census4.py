import bz, numpy as np
from census2 import load
def seglens(psi,C,c,n):
    a=np.arange(C[c],C[c+1]); isA=np.zeros(n,bool); isA[a]=True
    r=psi[a].copy(); steps=np.ones(len(a),dtype=np.int64); act=np.arange(len(a))
    while len(act):
        hit=isA[r[act]]; act=act[~hit]
        r[act]=psi[r[act]]; steps[act]+=1
    return steps
res=[]
for path,pick in [('/home/user/mibz2/corpora/wikidata.bz2',range(0,230,46)),
                  ('/tmp/claude-0/s/981742047983/scratchpad/dist/c00.bin',[10,200]),
                  ('/tmp/claude-0/s/981742047983/scratchpad/dist/c07.bin',[10,200])]:
    data,bl,sel=load(path,pick)
    for i in sel:
        b=bz.decode_block(data,bl[i]); L=b['L']; n=len(L)
        psi=np.argsort(L,kind='stable'); cnt=np.bincount(L,minlength=256); C=np.concatenate(([0],np.cumsum(cnt)))
        out={}
        for c in range(256):
            if 64<=cnt[c]<=4096:
                s=seglens(psi,C,c,n); out[c]=(len(s),s.max()/n)
        nl=out.get(10); best=min(out.items(),key=lambda kv:kv[1][1])
        # share of block in the 8 largest lanes of the oracle byte, and lanes needed so max<=n/32
        print(path.split('/')[-1],i,'newline',None if nl is None else (nl[0],round(nl[1],3)),'| oracle-best byte',best[0],'K',best[1][0],'max/n',round(best[1][1],3),'| median over usable bytes max/n',round(float(np.median([v[1] for v in out.values()])),3),len(out),'usable bytes')
