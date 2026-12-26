# tags every first-in-block store with its region (b2.tag, one byte a record) and writes claim events (claims.txt):
#   C block pos class line n region       F block pos need_lines end_line skip_from skip_to     (page tape)
import numpy as np, sys
A,O=sys.argv[1],sys.argv[2]; r=np.memmap(A+'/b2.u32',dtype=np.uint32,mode='r'); I=np.loadtxt(A+'/b2.idx',dtype=np.int64)
tag=np.memmap(O+'/b2.tag',dtype=np.uint8,mode='w+',shape=(len(r),)); out=open(O+'/claims.txt','w')
# regions: 1 tail 2 head(hdr, arena) 3 queues 4 words 5 strips 6 syms 7 tape 8 dict 9 heap
st=[]; fe=[]
for bi,b in enumerate(I):
    if not b[4]: continue
    v=np.asarray(r[b[0]:b[0]+b[1]]); cl=(v>>29).astype(np.int64); l=(v&0xfffffff).astype(np.int64); q=l>>14; w=(v>>28&1)==1
    key=cl<<28|l
    # the traced fill of the page tape
    tp=np.flatnonzero(cl==2); tl=l[tp]; sf=st_=0; end=0
    if len(tp)>200 and w[tp[0]] :
        d=np.diff(tl); k=0
        bad=np.flatnonzero((d<0)|(d>1)); k=(bad[0] if len(bad) else len(d))
        if tl[k]-tl[0]>1500: sf,st_=tp[0],tp[k]+1; end=int(tl[k])+1
    rs=int((l[cl==1]).max())+1
    need=rs//2+98*8 if not end else end
    if end: fe.append((end,rs/2+784, int(tl[0])))
    ch=tp[tp>=st_][0]
    if not end:
        end=int(tl.max())+1; end=8016
    print('F',bi,sf if st_ else ch,need,end,sf,st_,file=out)
    keep=np.ones(len(v),bool); keep[sf:st_]&=~(cl[sf:st_]==2)
    ki=np.flatnonzero(keep); u,f=np.unique(key[ki],return_index=True); f=ki[f]; uc=u>>28; ul=u&0xfffffff; ds=w[f]
    reg=np.zeros(len(u),np.uint8)
    lf=f[uc==1].min(); rle=(uc==0)&((ul>>14)==40)
    reg[rle&(f<lf)]=3; reg[rle&(f>=lf)]=4
    wl=f[reg==4].max(); 
    lk=(uc==1); hot=ul[lk&(f<=wl)].max()+1
    reg[lk&(ul<hot)]=2; reg[lk&(ul>=hot)]=1
    reg[(uc==0)&((ul>>14)==41)]=5
    sy=(uc==0)&(((ul>>14)==42)|((ul>=64152)&(ul<73728)&(f>0.018*b[1])&(f<0.14*b[1]))); reg[sy]=6
    reg[uc==2]=7; reg[uc==3]=8; reg[(uc==0)&(reg==0)]=9
    reg[~ds]=0
    tag[b[0]+f]=reg
    row=[(reg==k).sum() for k in range(1,10)]; ov=[0]*10; ncl=[0]*10
    def step(k,S,mn=1,org=None):
        z=reg==k; 
        if not z.any(): return
        L=ul[z]; F=f[z]; C=uc[z]; 
        if k==8: parts=[(C==3)&(L<16384),(C==3)&(L>=16384)&(L<40000),(C==3)&(L>=40000)]
        else: parts=[np.ones(len(L),bool)]
        for p in parts:
            if not p.any(): continue
            Lp,Fp=L[p],F[p]; o=Lp.min(); s=(Lp-o)//S
            for x in np.unique(s):
                m=s==x; c=C[p][0]; print('C',bi,Fp[m].min(),c,o+x*S,S,k,file=out); ncl[k]+=1; ov[k]+=S-m.sum()
    z=reg==1; print('C',bi,f[z].min(),1,hot,rs-hot,1,file=out); ncl[1]=1; ov[1]=rs-hot-z.sum()
    # header and arena: two exact extents are known, taken here as one
    z=reg==2; print('C',bi,f[z].min(),1,ul[z].min(),hot-ul[z].min(),2,file=out); ncl[2]=1; ov[2]=hot-ul[z].min()-z.sum()
    step(3,32); step(4,64); step(5,64); step(6,64); step(8,64)
    z=np.flatnonzero(reg==9); L=ul[z]; 
    for g in np.split(z,np.flatnonzero(np.diff(L)!=1)+1):
        if len(g)>=32: print('C',bi,f[g].min(),0,ul[g][0],len(g),9,file=out); ncl[9]+=1
    # share of first stores that follow a neighbour, in order of first store, two streams back
    sq=[]
    for k in range(1,10):
        z=reg==k; o=np.argsort(f[z]); L=ul[z][o]; n=len(L); s=np.zeros(n,bool)
        for h in range(1,17): s[h:]|=np.abs(L[h:]-L[:-h])<=1
        s1=np.zeros(n,bool); s1[1:]=np.abs(np.diff(L))<=1
        sq+= [s1.mean(),s.mean()] if n else [0,0]
    st.append(row+ov[1:]+ncl[1:]+sq)
M=np.mean(st,0); n=['tail','head','queues','words','strips','syms','tape','dict','heap']
print(len(st),'blocks; region lines, overclaim, calls, next-line share, near one of the last 16')
for k in range(9): print(f'{n[k]:7}',*np.round([M[k],M[9+k],M[18+k],M[27+2*k],M[28+2*k]],2))
fe=np.array(fe); print('fill traced in',len(fe),'end',fe.mean(0),'need err',np.abs(fe[:,0]-fe[:,1]).max())
