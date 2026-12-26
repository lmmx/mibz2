# page phase and segments of the tape, from the order in which the finish reads it. Writes A/b2.tmap: per full block, line -> frame-ordered line
import numpy as np,sys
A=sys.argv[1]; F=int(sys.argv[2]) # pages of 512 B a frame
idx=[list(map(int,x.split())) for x in open(A+'/b2.idx')]
r=np.memmap(A+'/b2.u32',dtype=np.uint32,mode='r'); out=open(sys.argv[3],'wb'); st=[]
for i,(at,k,f,ch,full,swap) in enumerate(idx):
    m=np.arange(65536,dtype=np.uint32)
    if full:
        x=np.asarray(r[at+k:at+k+f]); t=(x[(x>>29)==2]&0xfffffff).astype(np.int64)
        t=t[np.r_[True,t[1:]!=t[:-1]]]
        j=np.flatnonzero(np.diff(t)!=1)+1; ph=np.bincount(t[j]%8,minlength=8); p=int(ph.argmax())
        # runs of consecutive lines; split a run at page starts; a page is the group it starts in
        js=np.r_[0,j]; ln=np.diff(np.r_[js,len(t)]); seq=[]; tail={}; u=np.unique(t); pg=(t-p)>>3
        for a_,n_ in zip(js,ln):
            while n_>0: # adjacent pages read one after the other make one run
                q=int((t[a_]-p)>>3)
                if q not in tail: seq.append(q); tail[q]=n_<8
                a_+=8; n_-=8 if n_>9 else n_
        seq=list(dict.fromkeys(seq))
        slot=0; segs=1; prev=None; mm={}
        for q in seq:
            if prev is not None and q>prev: # address rose: another segment (a fall may be one too, so segments are undercounted)
                slot=(slot+F-1)//F*F; segs+=1
            elif prev is not None and tail[prev]: slot=(slot+F-1)//F*F; segs+=1
            mm[q]=slot; slot+=1; prev=q
        M=slot
        for l in range(65536):
            q=(l-p)>>3
            if q in mm: m[l]=mm[q]*8+((l-p)&7)
            else: m[l]=min(65535,M*8+(l&7)+ (0 if q<0 else 8))
        st.append((ph.max()/ph.sum(),len(seq),segs,slot/F,len(u)))
    m.tofile(out)
print('phase share, pages, segments, frames, lines',np.mean(st,0).round(2),np.min(st,0).round(2),np.max(st,0).round(2))
