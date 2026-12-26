# w.bin + w.jobs -> b2.u32, b2.idx, b2.seq
import numpy as np, json, sys
A=sys.argv[1]; ex=json.load(open(A+'/ex.json'))
L=[x.split() for x in open(A+'/w.jobs')]
dst=int(L[0][1]); mark=int(L[1][1])>>6; J=[list(map(int,x[1:])) for x in L[2:]]
a=np.memmap(A+'/w.bin',dtype=np.uint64,mode='r'); n=len(a); print(n,'records')
ev=[]
for s in range(0,n,1<<25):
    l=(np.asarray(a[s:s+(1<<25)])>>np.uint64(2)).astype(np.int64)
    for i in np.flatnonzero((l>=mark)&(l<mark+16)): ev.append((s+int(i),int(l[i]-mark)))
ev=[(p,k) for (p,k) in ev if (int(a[p])&1)]  # an atomic add leaves a load and a store
ps=[p for p,k in ev if k==0]; pe=[p for p,k in ev if k==1]; ch=[p for p,k in ev if k==2]; fe=[p for p,k in ev if k==3]
print(len(ps),len(pe),len(ch),len(fe)); assert len(ps)==len(J)==len(pe)==len(fe)
P={k:np.array([p for p,q in ev if q==k]) for k in range(4,12)}; rf=open(A+'/b2.rel','w'); chk=[]
nw=len(ex['warm']); out=open(A+'/b2.u32','wb'); idx=open(A+'/b2.idx','w'); at=0; stat=[]; job={}; inp=0
pages=None
import collections
tot=collections.Counter(); wlines=[]
for j in range(nw,len(J)):
    v=J[j]; s,m,e=ps[j]+1,pe[j],fe[j]
    x=np.asarray(a[s:e]); l=(x>>np.uint64(2)).astype(np.int64); wr=(x&np.uint64(1)).astype(np.uint32)
    k=m-s; plan=np.arange(len(l))<k
    c=np.zeros(len(l),np.uint32); r=np.full(len(l),-1,np.int64)
    i,ln,pre0,ll0,pre1,prec,ll1,llc,sl,slc,wi,wic,lo,loc,np_,npc,sg,sgc,plen,ed,edc,rl,rlc,data,bb,stp,stc,syp,syc,wd,wdc,nq=v[:32]; qf=v[32:32+nq]; tf=v[33+nq:]; assert len(tf)==v[32+nq]
    full=plen!=0; swap=int(pre0!=pre1)
    def put(p,q,cl,lo_,cap,off=0):
        if lo_<4096 or cap==0: return
        f=lo_>>6; t=(lo_+cap-1)>>6; z=(l>=f)&(l<=t)&(r<0)
        if q is not None: z&=q
        c[z]=cl; r[z]=l[z]-f+off
    put(0,None,4,dst,56<<20)
    out_m=(c==4)&(r>=0)
    # output lines relative to the block's first
    first=l[out_m].min(); r[out_m]=l[out_m]-first; assert not (out_m&plan).any(), 'output in plan'
    put(0,None,5,data,len(open(A+'/ex.bz2','rb').read()))
    z=c==5; 
    if z.any(): r[z]-=r[z].min()
    # inside the plan the two byte buffers: pre0 is the program's, ll0 the decoder's
    put(0,plan,2,pre0,1100000); put(0,plan,6,ll0,1100000); put(0,~plan,2,pre1,1100000)
    if full:
        put(0,None,3,sl,slc,0); put(0,None,3,lo,loc,16384); put(0,None,3,wi,wic,40000)
    put(0,None,7,np_,npc,0); put(0,None,7,sg,sgc,1024)
    put(0,None,1,ed,edc)
    # frames: a queue's by its place among the block's own, before the tape's first mark; a tape's after
    cut_=P[9][(P[9]>=s)&(P[9]<=m)]; w9=int(cut_[-1])-s if len(cut_) else k
    early=np.arange(len(l))<w9
    for fs,q,cl,off in ((qf,early,0,40<<14),(tf,~early,2,0)):
        if not fs: continue
        o_=np.argsort(fs); g=np.array(fs)[o_]>>6; assert (np.array(fs)%2048==0).all()
        y=np.searchsorted(g,l,side='right')-1; z=q&(y>=0)&(r<0); y=np.maximum(y,0); z&=(l-g[y])<32
        c[z]=cl; r[z]=(o_[y]*32+l-g[y]+off)[z]
    put(0,None,0,wd,wdc,43<<14)
    put(0,None,0,rl,rlc,40<<14); put(0,None,0,stp,stc,41<<14); put(0,None,0,syp,syc,42<<14)
    r0=r.copy(); z=r<0; r[z]=l[z]
    if pages is None: pages={}
    u=np.unique(r[z]>>14)
    for y in u: pages.setdefault(int(y),len(pages))
    mp=np.array([pages[int(y)] for y in u]); r[z]=mp[np.searchsorted(u,r[z]>>14)]*16384+(r[z]&16383)
    assert r.max()<(1<<28) and r.min()>=0
    # lent and returned, in accesses from the plan's start; then the last use of what was lent
    t=[]
    for a_,b_ in ((5,9),(6,10),(7,11),(4,8)):
        for z_ in (a_,b_):
            y=P[z_][(P[z_]>=s)&(P[z_]<=m)] if len(P[z_]) else []
            t.append(int(y[-1])-s if len(y) else -1)
    use=[]
    for lo_,cap_ in ((-1,1),(stp,stc),(ed,edc),(syp,syc)):
        z=np.flatnonzero((c[:k]==0)&((r0[:k]>>14)==40)) if lo_<0 else np.flatnonzero((l[:k]>=lo_>>6)&(l[:k]<=(lo_+cap_-1)>>6)) if lo_>4096 and cap_ else []
        use+= [int(z[0]),int(z[-1])] if len(z) else [-1,-1]
    print(*t,*use,file=rf)
    if full: wlines.append((len(np.unique(r0[(r0>>14)==43])),nq,len(tf),int((c==2).sum())))
    if full: chk.append([t[1]-use[1],t[3]-use[3],t[5]-use[5],t[7]-use[7],k]+[x/k for x in t])
    (c<<29|wr<<28|r.astype(np.uint32)).tofile(out)
    cc=[p for p in ch if s<=p<m]; chase=(cc[0]-s) if cc else 0
    print(at,k,e-m,chase,int(full),swap,file=idx)
    job[ex['sel'][j-nw]]=j-nw; at+=e-s
    if full: stat.append([len(np.unique(r[c==q])) for q in range(8)]+[k,e-m,chase/k])
    else: tot['tiny']+=1; tot['tinyplan']+=k; tot['tinylines']+=len(np.unique(l)); tot['swap']+=swap
print(np.mean(stat,0).round(2)); print(tot, len(pages),[hex(p<<20) for p in pages])
# the call's order: each full block by the nearest traced one, each short block by the traced ones in turn
tiny=[job[i] for i in ex['sel'] if ex['seq'][i]==0]; seq=[]; f=t=0
F=[job[i] for i in ex['sel'] if ex['seq'][i]==1]
for o in ex['seq']:
    if o: seq.append(F[min(f//4,len(F)-1)]); f+=1
    else: seq.append(tiny[t%len(tiny)]); t+=1
open(A+'/b2.seq','w').write('\n'.join(map(str,seq*4))+'\n')

chk=np.array(chk); print('returned less last use (queues, strips, links, symbols), plan, then lent and returned as shares of the plan'); print(np.median(chk,0).round(3)); print(chk.min(0).round(3)); print(chk.max(0).round(3))

print('word lines, queue frames, tape frames, tape accesses',np.mean(wlines,0).round(1))
