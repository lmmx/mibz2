import bz, numpy as np
from census2 import load
def fanin(L):
    n=len(L); ch=np.flatnonzero(L[1:]!=L[:-1])+1; st=np.concatenate(([0],ch)); w=np.diff(np.concatenate((st,[n])))
    cnt=np.bincount(L,minlength=256); C=np.concatenate(([0],np.cumsum(cnt)))
    seen=np.zeros(256,dtype=np.int64); dst=np.empty(len(st),dtype=np.int64)
    for j,(c,ww) in enumerate(zip(L[st],w)):
        dst[j]=C[c]+seen[c]; seen[c]+=ww
    fan=np.searchsorted(st,dst+w,side='left')-np.searchsorted(st,dst,side='left')
    return fan
def anchors(L,orig):
    n=len(L); psi=np.argsort(L,kind='stable'); F=np.sort(L); cnt=np.bincount(L,minlength=256)
    C=np.concatenate(([0],np.cumsum(cnt)))
    best=None
    for c in range(256):
        if 64<=cnt[c]<=4096:
            best=c if best is None or abs(np.log(cnt[c]/300))<abs(np.log(cnt[best]/300)) else best
    if best is None: return None
    a=np.arange(C[best],C[best+1]); isA=np.zeros(n,bool); isA[a]=True
    r=psi[a].copy(); steps=np.ones(len(a),dtype=np.int64); end=np.full(len(a),-1)
    act=np.arange(len(a))
    while len(act):
        hit=isA[r[act]]
        end[act[hit]]=r[act[hit]]
        act=act[~hit]
        r[act]=psi[r[act]]; steps[act]+=1
    # anchor permutation: anchor index -> index of anchor at end
    nxt=end-C[best]
    seen=np.zeros(len(a),bool); cyc=0
    for s in range(len(a)):
        if not seen[s]:
            cyc+=1; x=s
            while not seen[x]: seen[x]=True; x=nxt[x]
    return dict(byte=int(best),K=len(a),cycles=cyc,maxseg=int(steps.max()),meanseg=float(steps.mean()),
                lanes_ge8=len(a)>=8)
if __name__=='__main__':
    for path,pick in [('/home/user/mibz2/corpora/wikidata.bz2',range(0,230,29)),
                      ('/tmp/claude-0/s/981742047983/scratchpad/dist/c00.bin',[10,100,200,300]),
                      ('/tmp/claude-0/s/981742047983/scratchpad/dist/c07.bin',[10,100,200,300])]:
        data,bl,sel=load(path,pick)
        for i in sel:
            b=bz.decode_block(data,bl[i]); L=b['L']
            f=fanin(L); a=anchors(L,b['orig'])
            print(path.split('/')[-1],i,'runs',len(f),'fan>=4: %.3f'%(f>=4).mean(),'fan>=2: %.3f'%(f>=2).mean(),'max',int(f.max()),'| anchors',a)
