"""Count nested and restricted prefix queries on the exact same pre-edit data."""
from collections import Counter
import csv
from bisect import bisect_left
from pathlib import Path
import struct
import sys
from profile import save,sha

P = Path(__file__).resolve().parent
MODES = ["nested","global3","bands","bands-j1","chunks","chunks-j1","vector"]
FIELDS = ("active nonempty aa_hit suffix_hit full2 full3 compound all_prefix rank guard "
          "in_2 in_3 head dict second literal ge eq lt left right "
          "band_test band_take queue_seg queue_epoch queue_chunk queue_both "
          "source_edge source_u16 link_reads source_reads where_reads suffix_compound "
          "suffix_source suffix_link").split()


EXTRA = "third cut skip epoch_start ordinal first_saved".split()


class Reader:
    def __init__(self, fp):
        self.fp=fp

    def get(self,count):
        return struct.unpack(f"<{count}I",self.fp.read(count*4))

    def rows(self,n,width):
        data = self.fp.read(n*width*4)
        assert len(data)==n*width*4
        return list(struct.iter_unpack(f"<{width}I",data))


class Block:
    def __init__(self,src,p3):
        magic,n,m,bits,nb,nw,ns=src.get(7)
        assert magic==0x313150 and m==p3["m"] and nb==p3["bands"] and ns==p3["suffix"]
        self.n,self.m,self.bits,self.mask=n,m,bits,(1<<bits)-1
        self.j1=src.get(257)
        self.start=src.get(257)
        assert self.j1[-1]==m and self.start[-1]==nb
        self.edges=src.get(m)
        self.bands=src.rows(nb,3)
        self.words=src.rows(nw,2)
        self.suffix=src.rows(ns,4)
        aa,through,nh=src.get(3)
        raw=src.rows(nh,3)
        assert (aa,through-aa,nh-through)==(p3["aa_hit"],p3["suffix_hit"],p3["interior_hit"])
        self.aa=raw[:aa]
        self.more=raw[aa:through]
        self.interior=raw[through:]
        self.all=raw
        self.queues=[]
        self.ranges=[]
        self.chunks=[]
        last=0
        for a in range(256):
            q,spans=[],[]
            for end,dst,code in self.bands[self.start[a]:self.start[a+1]]:
                width=end-last
                assert width>0
                begin=len(q)
                for e in self.edges[dst:dst+width]:
                    y = e & self.mask
                    assert y<m and (not q or q[-1]<y) and e>>bits==code
                    q.append(y)
                spans.append((begin,len(q)))
                last=end
            self.queues.append(q)
            self.ranges.append(spans)
            # C=1008 usable ranks per chunk. In a chunk, all ranks prior
            # to the next epoch cut share a high 16-bit field.
            pieces=[]
            first=0
            for i in range(1,len(q)):
                if i%1008==0 or q[i-1]>>16 != q[i]>>16:
                    pieces.append((first,i))
                    first=i
            if q:
                pieces.append((first,len(q)))
            self.chunks.append(pieces)
        assert last==m and sum(bool(q) for q in self.queues)==p3["queues"]
        assert sum((len(q)+1007)//1008 for q in self.queues)==p3["chunks"]


def lower(lo,hi,cmp,upper,c):
    while lo<hi:
        mid=(lo+hi)//2
        if cmp(mid) < int(upper):
            c["right"]+=1
            lo=mid+1
        else:
            c["left"]+=1
            hi=mid
    return lo


def check(block,mode):
    c=Counter()
    flat="flat" in mode
    epoch="epoch" in mode
    omit="last" in mode
    b=block
    edges,mask,bits,words=b.edges,b.mask,b.bits,b.words
    aa,more=[],[]
    j2=[(0,0)]*256

    def locate(r,k,a):
        while True:
            c["where_reads"]+=1
            e=edges[r]
            n=words[e>>bits][0]
            if k<n:
                return (r,k,a)
            k-=n
            r=e&mask

    def read(i):
        c["source_edge"]+=1
        return edges[i]&mask

    def rank(y,lo,hi):
        c["rank"]+=1
        return -1 if y<lo else 1 if y>=hi else 0

    def cmp2(y):
        c["head"]+=1
        e=edges[y]
        code=e>>bits
        if code<256:
            c["literal"]+=1
            return rank(e&mask,lo1,hi1)
        c["dict"]+=1
        return ((words[code][1]>>8)&255)-a

    def global2(y):
        c["full2"]+=1
        return cmp2(y)

    def global3(y):
        c["full3"]+=1
        c["head"]+=1
        e=edges[y]
        code=e>>bits
        if code<256:
            c["literal"]+=1
            return rank(e&mask,lo2,hi2)
        c["dict"]+=1
        length,p=words[code]
        if length==2:
            return rank(e&mask,lo1,hi1)
        return (p>>16)-a

    def direct(y,k):
        c["compound"]+=1
        if flat:
            hop=0
            need=k
            while True:
                c["head"]+=1
                if hop==1:
                    c["second"]+=1
                elif hop==2:
                    c["third"]+=1
                e=edges[y]
                code=e>>bits
                c["literal" if code<256 else "dict"]+=1
                length,p=words[code]
                for i in range(min(length,need)):
                    v=((p>>(8*i))&255)-a
                    if v:
                        return v
                if length>=need:
                    return 0
                need-=length
                y=e&mask
                hop+=1
        z=rank(y,lo1,hi1)
        if z:
            return z
        c[f"in_{k}"]+=1
        if k==2:
            return cmp2(y)
        c["head"]+=1
        e=edges[y]
        code=e>>bits
        if code<256:
            c["literal"]+=1
            n=e&mask
            z=rank(n,lo1,hi1)
            if z:
                return z
            c["second"]+=1
            return cmp2(n)
        c["dict"]+=1
        length,p=words[code]
        z=((p>>8)&255)-a
        if z:
            return z
        if length==2:
            return rank(e&mask,lo1,hi1)
        return (p>>16)-a

    def emit(dst,span,lo,hi,k,add):
        # Match the existing sequence of reads, including re-reading
        # the two endpoints of each selected band.
        y0,y1=read(dst),read(dst+span-1)
        if y1<lo or y0>=hi:
            return
        low=dst if y0>=lo else lower(dst+1,dst+span,lambda j:read(j)-lo,False,c)
        for j in range(low,dst+span):
            y=read(j)
            if y>=hi:
                return
            add.append(locate(y,k,a))

    def qrank(j):
        c[source]+=1
        return q[j]

    def scan(begin,end,y_at,k,add):
        # All rank probes at an intersection where callers may not
        # have any prefix bound. A strict positive ends all later pieces.
        def query(j):
            return direct(y_at(j),k)
        if begin==end:
            return False
        last=query(end-1)
        if last<0:
            c["lt"]+=1
            return False
        c["ge"]+=1
        if omit and end-begin>4:
            c["first_saved"]+=1
            i=lower(begin,end-1,query,False,c)
            first=None
        else:
            first=last if end==begin+1 else query(begin)
            if first>0:
                return True
            i=begin if first==0 else lower(begin+1,end-1,query,False,c)
        while i<end:
            y=y_at(i)
            value=first if i==begin and first is not None else last if i==end-1 else direct(y,k)
            if value>0:
                return True
            assert value==0
            c["eq"]+=1
            add.append(locate(y,k,a))
            i+=1
        return False

    for a in range(256):
        q=b.queues[a]
        lo1,hi1=b.j1[a:a+2]
        if not q or (not flat and lo1==hi1):
            continue
        c["active"]+=1
        source="source_edge" if mode.startswith("bands") or mode in ("nested","global3") else "source_u16"
        s,t=b.start[a:a+2]
        spans=b.ranges[a]
        if mode in ("nested","global3"):
            if mode=="nested":
                lo2=lower(lo1,hi1,global2,False,c)
                hi2=lower(lo2,hi1,global2,True,c)
                j2[a]=(lo2,hi2)
                if lo2==hi2:
                    continue
                lo3=lower(lo2,hi2,global3,False,c)
                hi3=lower(lo3,hi2,global3,True,c)
            else:
                lo3=lower(lo1,hi1,lambda j:direct(j,3),False,c)
                hi3=lower(lo3,hi1,lambda j:direct(j,3),True,c)
            if lo3==hi3:
                continue
            c["nonempty"]+=1
            def bound(j):
                c["band_test"]+=1
                return qrank(spans[j][1]-1)-lo3
            first=lower(0,len(spans),bound,False,c)
            for j in range(first,len(spans)):
                p,e=spans[j]
                c["band_take"]+=1
                if qrank(p)>=hi3:
                    break
                emit(b.bands[s+j][1],e-p,lo3,hi3,3,aa)
        elif mode=="vector":
            scan(0,len(q),qrank,3,aa)
        else:
            use_chunks=mode.startswith("chunks")
            guard=mode.endswith("-j1")
            pieces=b.chunks[a] if use_chunks else spans
            start,stop=0,len(q)
            left,right=0,len(pieces)
            if epoch:
                # Arithmetic models the two existing Spill.cuts entries.
                e0=lo1>>16
                e1=(hi1-1)>>16
                if e0:
                    c["cut"]+=1
                    start=bisect_left(q,e0<<16)
                if e1 < b.m>>16:
                    c["cut"]+=1
                    stop=bisect_left(q,(e1+1)<<16)
                if start==stop:
                    c["skip"]+=1
                    continue
                if use_chunks:
                    c["epoch_start"]+=start//1008
                    left=bisect_left(pieces,(start,0))
                    right=bisect_left(pieces,(stop,0))
                    assert pieces[left][0]==start and pieces[right-1][1]==stop
                else:
                    def ordinal(j):
                        c["ordinal"]+=1
                        return pieces[j][1]
                    if start:
                        left=lower(0,len(pieces),lambda j:ordinal(j)-start,True,c)
                    if stop<len(q):
                        right=1+lower(left,len(pieces),lambda j:ordinal(j)-stop,False,c)
            def test(j):
                c["band_test"]+=1
                y=qrank(min(stop,pieces[j][1])-1)
                return y-lo1 if guard else direct(y,3)
            first=left if use_chunks else lower(left,right,test,False,c)
            for j in range(first,right):
                x,y=pieces[j]
                x,y=max(x,start),min(y,stop)
                assert x<y
                if use_chunks:
                    c["queue_seg"]+=1
                    if x!=start:
                        at_chunk=x%1008==0
                        at_epoch=q[x-1]>>16 != q[x]>>16
                        c["queue_chunk"]+=at_chunk
                        c["queue_epoch"]+=at_epoch
                        c["queue_both"]+=at_chunk and at_epoch
                else:
                    c["band_take"]+=1
                if guard:
                    c["guard"]+=1
                    if qrank(y-1)<lo1:
                        continue
                    if qrank(x)>=hi1:
                        break
                if scan(x,y,qrank,3,aa):
                    break
    assert aa==b.aa,(mode,aa[:3],b.aa[:3])
    before=c.copy()
    for dst,span,a,maximum in b.suffix:
        lo1,hi1=b.j1[a:a+2]
        if mode=="nested":
            lo2,hi2=j2[a]
            if lo2<hi2:
                emit(dst,span,lo2,hi2,2,more)
        elif flat or lo1<hi1:
            scan(dst,dst+span,read,2,more)
        if maximum>=3:
            if flat:
                scan(dst,dst+span,read,1,more)
            elif lo1<hi1:
                emit(dst,span,lo1,hi1,1,more)
            if maximum>=4:
                for j in range(dst,dst+span):
                    more.append(locate(read(j),0,a))
    assert aa+more+b.interior==b.all,(mode,more[:3],b.more[:3])
    c.update(aa_hit=len(aa),suffix_hit=len(more))
    c["all_prefix"]=c["full2"]+c["full3"]+c["compound"]
    c["link_reads"]=c["head"]+c["source_edge"]
    c["source_reads"]=c["source_edge"]+c["source_u16"]
    c["suffix_link"]=c["link_reads"]-before["head"]-before["source_edge"]
    c["suffix_source"]=c["source_edge"]-before["source_edge"]
    c["suffix_compound"]=c["compound"]-before["compound"]
    assert set(c)<=set(FIELDS+EXTRA)
    return c


def main(work,out):
    with (P/"results/P3.tsv").open() as f:
        old=[{k:int(v) for k,v in r.items()} for r in csv.DictReader(f,delimiter="\t")
             if r["block"]!="total"]
    assert len(old)==117
    trace=work/"p11.trace"
    note=(work/"p11.check").read_text().strip()
    assert note=="217 blocks, 117 Programs, 105300074 prefix bytes checked"
    total={m:Counter() for m in MODES}
    rows=[]
    with trace.open("rb") as fp:
        src=Reader(fp)
        for r in old:
            block=Block(src,r)
            for mode in MODES:
                c=check(block,mode)
                assert c["active"]==r["j1"]
                total[mode].update(c)
                rows.append([r["block"],mode]+[c[k] for k in FIELDS])
        assert not fp.read(1)
    out.mkdir(exist_ok=True,parents=True)
    base=total["nested"]
    summary=[]
    for mode,c in total.items():
        f=c["link_reads"]/base["link_reads"]
        print(mode,*(c[k] for k in "active nonempty compound all_prefix head second band_test queue_seg link_reads".split()),round(f,5))
        summary.append([mode]+[c[k] for k in FIELDS]+[f"{f:.8f}"])
    save(out/"counts.tsv",["block","method"]+FIELDS,rows)
    save(out/"summary.tsv",["method"]+FIELDS+["relative_link_reads"],summary)
    save(out/"inputs.tsv",["binary_sha256","trace_sha256","check"],
         [[sha((work/"bin/p11-visit-D").read_bytes()),sha(trace.read_bytes()),note]])


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
