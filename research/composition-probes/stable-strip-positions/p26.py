"""Two terminal orders. P24 identity checks plus legal-padding census."""
from collections import Counter
from bisect import bisect_right
from pathlib import Path
import sys
import struct

import inventory,p11,p13,p24
from profile import save,sha


def ordered(data,b,witness):
    active,_=p24.terminals(*data)
    table,_=p24.addresses(b)
    entries=[]
    ext=data[0]["nodes"]
    band=0
    for x,y,w,h,node in active:
        s=b.m+x-w
        more=False
        while s<b.m+x:
            end,dst,code=b.bands[band]
            assert s<end<=b.m+x
            a=bisect_right(b.start,band)-1
            base=b.bands[b.start[a]-1][0] if b.start[a] else 0
            assert base<=s<end<=base+len(b.queues[a])
            while s<end:
                i=s-base
                q=b.queues[a]
                epoch=q[i]>>16
                ptr=table[a,i//1008]+i%1008
                hi=(code<<b.bits)|(epoch<<16)
                n=min(end-s,1008-i%1008,bisect_right(q,(epoch+1)*65536-1,i)-i)
                assert 0<n<=1008
                if more:
                    ext+=1
                entries.append((node,ext if more else node,ptr,n,hi,dst,band))
                more=True
                s+=n
                dst+=n
            band+=1
    assert band==len(b.bands)
    bottom=sorted(range(len(entries)),key=lambda i:entries[i][5])
    proof=[]
    dest=0
    for k,i in enumerate(bottom):
        node,id,pos,n,hi,dst,j=entries[i]
        assert dst==dest
        after=entries[bottom[k+1]][1] if k+1<len(bottom) else 0
        proof.append((id,after,pos,n,hi))
        dest+=n
    assert dest==b.m
    assert sha(bytes(str(proof),"ascii"))==witness
    return entries,bottom


def padding(b,entries,bottom):
    c=Counter(blocks=1,pieces=len(entries),pairs=len(entries)-1)
    # Each position is owned by a single final record. Compare
    # its ordinal with all overlapping records already written.
    covered=[0]*b.m
    for i,(_,_,pos,n,hi,dst,j) in enumerate(entries):
        covered[dst:dst+n]=[i]*n
        assert pos%1024+n<=1008
    covered.extend([len(entries)]*15)
    for k,i in enumerate(bottom):
        node,id,pos,n,hi,dst,j=entries[i]
        last=k+1==len(bottom)
        if not last:
            nxt=bottom[k+1]
            n2,_,_,w,_,dst2,_=entries[nxt]
            assert dst2==dst+n
            c["same_node"]+=int(node==n2)
        for t in (4,8,16):
            pad=(-n)%t
            need=dst+n+pad
            assert pos%1024+n+pad<=1024 and need<=b.m+15
            c[f"pad{t}"]+=pad
            c[f"guard{t}"]+=int(need>b.m)
            if not pad: continue
            used=covered[dst+n:need]
            conflict=int(min(used)<i)
            c[f"overlap{t}"]+=1
            c[f"conflict{t}"]+=conflict
            if n<t:
                c[f"short{t}"]+=1
                c[f"short_guard{t}"]+=int(need>b.m)
                c[f"short_conflict{t}"]+=conflict
                c[f"seam{t}"]+=int(not last and node==n2)
                naive=last or nxt>i
                cert=last or (nxt>i and w>=pad)
                assert not (cert and conflict)
                c[f"neighbour{t}"]+=int(cert)
                c[f"false{t}"]+=int(naive and conflict)
                c[f"safe_missed{t}"]+=int(not cert and not conflict)
    for name,order in [("top",range(len(entries))),("bottom",bottom)]:
        start=0
        for k,i in enumerate(order):
            _,_,p,n,hi,dst,j=entries[i]
            if k:
                c[name+"_src_same"]+=int(p==pend)
                c[name+"_dst_same"]+=int(dst==dend)
                c[name+"_src_line"]+=int(p//32==(pend-1)//32)
                c[name+"_dst_line"]+=int(dst//16==(dend-1)//16)
                c[name+"_src_far"]+=int(abs(p-pend)>=32)
                c[name+"_dst_far"]+=int(abs(dst-dend)>=16)
            if name=="bottom":
                assert dst==start
                start+=n
            pend=p+n
            dend=dst+n
    return c


def main(work,out):
    witness={int(r["block"]):r["witness_sha256"] for r in p13.table("P24/pressure")}
    old=p13.by_block("P3")
    trace=work/"p11.trace"
    assert sha(trace.read_bytes())==p13.table("P11/inputs")[0]["trace_sha256"]
    out.mkdir(parents=True,exist_ok=False)
    per=[]
    total=Counter()
    with trace.open("rb") as f,(out/"positions.bin").open("wb") as buf:
        source=p11.Reader(f)
        for data in inventory.blocks(work/"stock.trace",217):
            ix=data[0]["block"]
            b=p11.Block(source,old[ix])
            entries,bottom=ordered(data,b,witness[ix])
            c=padding(b,entries,bottom)
            per.append((ix,c))
            total.update(c)
            buf.write(struct.pack("<I",len(entries)))
            buf.write(b"".join(struct.pack("<5I",id,p,n,dst,j)
                              for _,id,p,n,_,dst,j in entries))
        assert not f.read(1) and len(per)==117
    check=p13.table("P24/counts")[-1]
    assert total["pieces"]==int(check["records"])
    for t in (4,8,16):
        assert total[f"pad{t}"]==int(check[f"pad{t}"])
    print(dict(total))
    keys=sorted(total)
    save(out/"padding.tsv",["block"]+keys,
         [[i]+[c[k] for k in keys] for i,c in per+[("total",total)]])


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
