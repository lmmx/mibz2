"""Paper-only lower-bound geometry. P11 hit order is the byte-for-byte oracle."""
from bisect import bisect_left
from collections import Counter
from pathlib import Path
import sys

from p11 import Block,Reader
from p13 import table,by_block
from profile import save,sha

MODES=("global","global2lo","global23","bands","bands2",
       "queue","queue-last","queue-both","fixed","fixed-last","fixed-both")
FIELDS=("active j2 j3 matched aa_hit suffix_hit located head dictionary second rank "
        "global_head global_mid band_mid band_open band_more backwards reread "
        "queue_seg skip cut jump carry source_edge source_u16 midpoint right "
        "slot guard decision single saved after eq first last source_total links "
        "aa_links aa_source aa_mid suffix_links suffix_source suffix_mid").split()


class Paper:
    def __init__(self,b,mode):
        self.b=b
        self.mode=mode
        self.c=Counter()
        self.out=[]
        self.worst=0
        self.j2=[(0,0)]*256

    def rank(self,y,pair):
        self.c["rank"]+=1
        return -1 if y<pair[0] else int(y>=pair[1])

    def head(self,y):
        self.c["head"]+=1
        e=self.b.edges[y]
        code=e>>self.b.bits
        self.c["dictionary"]+=int(code>=256)
        return e&self.b.mask,code

    def second(self,y):
        t,code=self.head(y)
        if code<256:
            return self.rank(t,self.j1)
        return ((self.b.words[code][1]>>8)&255)-self.a

    def third(self,y):
        t,code=self.head(y)
        if code<256:
            return self.rank(t,self.j2[self.a])
        size,p=self.b.words[code]
        if size==2:
            return self.rank(t,self.j1)
        return (p>>16)-self.a

    def three(self,y):
        t,code=self.head(y)
        if code<256:
            z=self.rank(t,self.j1)
            if z:
                return z
            self.c["second"]+=1
            return self.second(t)
        size,p=self.b.words[code]
        z=((p>>8)&255)-self.a
        if z:
            return z
        return self.rank(t,self.j1) if size==2 else (p>>16)-self.a

    def cmp(self,y):
        self.c["decision"]+=1
        if self.mode in ("bands2","global23"):
            z=self.rank(y,self.j2[self.a])
            return z if z else self.third(y)
        z=self.rank(y,self.j1)
        return z if z else self.three(y)

    def push(self,y,k):
        assert len(self.out)<4096
        self.c["eq"]+=1
        while True:
            self.c["located"]+=1
            e=self.b.edges[y]
            n=self.b.words[e>>self.b.bits][0]
            if k<n:
                self.out.append((y,k,self.a))
                return
            y=e&self.b.mask
            k-=n

    def bound(self,l,h,get,compare,upper=False,fixed=False):
        # Return the saved index, value and sign of the left move. If the
        # answer is h, best is empty. Fixed has one bit per level, testing
        # its index before reading a value.
        best=None
        def probe(i):
            nonlocal best,l
            self.c["midpoint"]+=1
            y=get(i)
            z=compare(y)
            if z<int(upper):
                l=i+1
                self.c["right"]+=1
            else:
                best=(i,y,z)
        if fixed:
            for bit in reversed(range((h-l).bit_length())):
                i=l+(1<<bit)-1
                self.c["slot"]+=1
                if i<h:
                    probe(i)
                else:
                    self.c["guard"]+=1
        else:
            while l<h:
                probe((l+h)//2)
                if best:
                    h=best[0]
        assert best is None or best[0]==l
        return best

    def prefix(self):
        c=self.c
        before,mid=c["head"],c["midpoint"]
        lo,hi=self.j1
        try:
            if self.mode!="global":
                p=self.bound(lo,hi,int,self.second)
                if p is None or p[2]:
                    return None
                c["j2"]+=1
                lo=p[0]
                if self.mode!="global2lo":
                    r=self.bound(lo,hi,int,self.second,upper=True)
                    if r:
                        hi=r[0]
                    self.j2[self.a]=(lo,hi)
            if self.mode=="bands2":
                return lo
            p=self.bound(lo,hi,int,self.third if self.mode=="global23" else self.three)
            if p is None or p[2]:
                return None
            c["j3"]+=1
            return p[0]
        finally:
            c["global_head"]+=c["head"]-before
            c["global_mid"]+=c["midpoint"]-mid

    def y(self,i):
        self.c["source_edge"]+=1
        return self.q[i]

    def bands(self):
        c=self.c
        target=self.prefix() if self.mode!="bands" else 0
        if target is None:
            return
        spans=self.b.ranges[self.a]
        glob=self.mode.startswith("global")
        match=(lambda y:y-target) if glob else self.cmp
        old=c["midpoint"]
        p=self.bound(0,len(spans),lambda j:self.y(spans[j][1]-1),match)
        c["band_mid"]+=c["midpoint"]-old
        if p is None:
            return
        j,t,z=p
        l,h=spans[j]
        c["band_open"]+=1
        if not glob and z==0:
            i=h-1
            while i>l:
                c["backwards"]+=1
                if self.cmp(self.y(i-1)):
                    break
                i-=1
            self.worst=max(self.worst,h-i)
            # The locator needs the rank in ascending order. Count rereads.
            for x in range(i,h-1):
                c["reread"]+=1
                self.push(self.y(x),3)
            self.push(t,3)
        else:
            p=self.bound(l,h-1,self.y,match)
            if p is None and not glob:
                return
            i=h-1 if p is None else p[0]
            while i<h:
                y=p[1] if p and i==p[0] else t if i==h-1 else self.y(i)
                if p and i==p[0] and not glob:
                    signed=p[2]
                elif not glob and i==h-1:
                    signed=z
                elif glob and y==target:
                    signed=0
                else:
                    signed=self.cmp(y)
                assert signed>=0
                if signed:
                    return
                self.push(y,3)
                i+=1
        for j2 in range(j+1,len(spans)):
            c["band_more"]+=1
            l,h=spans[j2]
            for i in range(l,h):
                y=self.y(i)
                if self.cmp(y):
                    return
                self.push(y,3)

    def source(self,j):
        self.c["source_u16"]+=1
        return self.q[j]

    def queue(self):
        c=self.c
        lo,hi=self.j1
        e0,e1=lo>>16,(hi-1)>>16
        c["cut"]+=int(e0>0)+int(e1<self.b.m>>16)
        begin=bisect_left(self.q,e0<<16)
        end=bisect_left(self.q,(e1+1)<<16)
        if begin==end:
            c["skip"]+=1
            return
        c["jump"]+=begin//1008
        chunks=self.b.chunks[self.a]
        first=bisect_left(chunks,(begin,0))
        assert chunks[first][0]==begin
        hit=False
        for j in range(first,len(chunks)):
            l,h=chunks[j]
            if l>=end:
                break
            c["queue_seg"]+=1
            top,bottom=h,l
            last=None
            p=None
            if "-" in self.mode:
                c["last"]+=1
                t=self.source(h-1)
                z=self.cmp(t)
                if z<0:
                    continue
                last=(h-1,t,z)
                top=h-1
                if top==l:
                    p=last
                    c["single"]+=1
                elif self.mode.endswith("-both"):
                    c["first"]+=1
                    t=self.source(l)
                    z=self.cmp(t)
                    if z>0:
                        return
                    if not z:
                        p=(l,t,0)
                    bottom=l+1
            if p is None:
                p=self.bound(bottom,top,self.source,self.cmp,fixed=self.mode.startswith("fixed"))
                if p:
                    c["saved"]+=1
                elif last:
                    p=last
                else:
                    continue
            i,y,z=p
            if z>0:
                return
            assert not z
            for x in range(i,h):
                if x!=i:
                    c["after"]+=1
                    if last and x==h-1:
                        _,y,z=last
                    else:
                        y=self.source(x)
                        z=self.cmp(y)
                    if z:
                        return
                c["carry"]+=hit
                self.push(y,3)
            hit=True

    def suffix(self):
        # Direct lower signed test per suffix except bands2, retaining J2.
        c=self.c
        def at(i):
            c["source_edge"]+=1
            return self.b.edges[i]&self.b.mask
        for dst,n,a,k in self.b.suffix:
            self.a=a
            self.j1=self.b.j1[a:a+2]
            for need in (2,1):
                if need==1 and k<3:
                    continue
                keep=need==2 and self.mode=="bands2"
                pair=self.j2[a] if keep else self.j1
                if pair[0]==pair[1]:
                    continue
                def classify(y):
                    z=self.rank(y,pair)
                    return self.second(y) if not z and need==2 and not keep else z
                # Use endpoints as in P12. If both are known nonnegative
                # the only possible hit starts at dst.
                last=at(dst+n-1)
                sign=classify(last)
                if sign<0:
                    continue
                t=last if n==1 else at(dst)
                z=sign if n==1 else classify(t)
                if z>0:
                    continue
                if z==0:
                    p=(dst,t,0)
                else:
                    p=self.bound(dst+1,dst+n-1,at,classify) or (dst+n-1,last,sign)
                for i in range(p[0],dst+n):
                    if i==p[0]:
                        _,y,z=p
                    elif i==dst+n-1:
                        y,z=last,sign
                    else:
                        y=at(i)
                        z=classify(y)
                    assert z>=0
                    if z:
                        break
                    self.push(y,need)
            if k>=4:
                for i in range(dst,dst+n):
                    self.push(at(i),0)

    def run(self):
        c=self.c
        for a,q in enumerate(self.b.queues):
            self.a,self.q=a,q
            self.j1=self.b.j1[a:a+2]
            if not q or self.j1[0]==self.j1[1]:
                continue
            c["active"]+=1
            prev=len(self.out)
            if self.mode.startswith(("queue","fixed")):
                self.queue()
            else:
                self.bands()
            c["matched"]+=len(self.out)>prev
        assert self.out==self.b.aa,(self.mode,self.out[:3],self.b.aa[:3])
        c["aa_hit"]=len(self.out)
        c["aa_source"]=c["source_edge"]+c["source_u16"]
        c["aa_links"]=c["head"]+c["source_edge"]
        c["aa_mid"]=c["midpoint"]
        self.suffix()
        assert self.out+self.b.interior==self.b.all and len(self.b.all)<4096
        c["suffix_hit"]=len(self.b.more)
        c["links"]=c["head"]+c["source_edge"]
        c["source_total"]=c["source_edge"]+c["source_u16"]
        for k,full in (("source","source_total"),("links","links"),("mid","midpoint")):
            c["suffix_"+k]=c[full]-c["aa_"+k]
        assert set(c)<=set(FIELDS)
        return c


def main(work,out):
    trace=work/"p11.trace"
    assert sha(trace.read_bytes())==table("P11/inputs")[0]["trace_sha256"]
    reference={(int(r["block"]),r["method"]):r for r in table("P11/counts")}
    rows=[]
    total={m:Counter() for m in MODES}
    worst=Counter()
    with trace.open("rb") as f:
        src=Reader(f)
        for i,r in by_block("P3").items():
            b=Block(src,r)
            for mode in MODES:
                m=Paper(b,mode)
                c=m.run()
                ref=reference[i,"nested"]
                assert c["active"]==int(ref["active"]) and c["located"]==int(ref["where_reads"])
                if mode.startswith("global"):
                    assert c["j3"]==int(ref["nonempty"])
                worst[mode]=max(worst[mode],m.worst)
                total[mode].update(c)
                rows.append([i,mode]+[c[k] for k in FIELDS]+[m.worst])
        assert not f.read(1)
    out.mkdir(parents=True,exist_ok=True)
    save(out/"counts.tsv",["block","method"]+FIELDS+["max_back_run"],rows)
    save(out/"summary.tsv",["method"]+FIELDS+["max_back_run"],
         [[m]+[c[k] for k in FIELDS]+[worst[m]] for m,c in total.items()])
    for m,c in total.items():
        print(f"{m:13}",*(c[k] for k in "matched j3 global_head band_more carry aa_mid aa_source aa_links links source_total".split()),worst[m])


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
