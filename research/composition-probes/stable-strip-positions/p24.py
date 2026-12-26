"""P24. Position accounting on the P0 and P11 traces, no decoder."""
from collections import Counter
from pathlib import Path
import sys

import inventory,p11,p13
from profile import save,sha


def terminals(r,thin,thick,rows,strips):
    # Name only original cells. Reproduce the stock identity for the
    # surviving piece of each contact without either mutable linked list.
    edges=inventory.partitions(r,thin,thick,rows,strips,Counter())
    ordered=sorted(edges,key=lambda e:(e[0]<=0,e[0]))
    a,b={},{}
    for id,(x,y,w,h) in enumerate(ordered,1):
        a[x]=b[y]=(x,y,w,h,id)
    assert len(a)==len(b)==r["nodes"]
    d=r["n"]
    steps=0
    while d:
        x=a.pop(d)
        y=b.pop(d)
        steps+=1
        if x==y:
            d-=x[2]
            continue
        _,j,aw,ax,i=x
        k,_,bw,by,l=y
        assert a.pop(k)==y and b.pop(j)==x
        w=min(aw,bw)
        assert 0<w<=d
        d-=w
        if aw<bw:
            a[k-w]=b[d]=(k-w,d,bw-w,by,l)
        elif bw<aw:
            a[d]=b[j-w]=(d,j-w,aw-w,ax,i)
        a[k]=b[j]=(k,j,w,ax+by,i if aw<=bw else l)
    assert steps==r["steps"]
    assert len(a)==len(b)==len(set(x[-1] for x in a.values()))
    return [v for _,v in sorted(a.items())],[v[-1] for _,v in sorted(b.items())]


def addresses(b):
    # Allocation of physical chunks in the direct front is stable by
    # the arrival of their first low-rank element, even at run crossings.
    chunks=sorted((q[k],a,k) for a,q in enumerate(b.queues) for k in range(0,len(q),1008))
    table={(a,k//1008):i*1024 for i,(_,a,k) in enumerate(chunks)}
    assert len(table)==len(chunks)
    low=[-1]*(1024*len(chunks))
    for index,(_,a,k) in enumerate(chunks):
        block=[v&65535 for v in b.queues[a][k:k+1008]]
        start=index*1024
        low[start:start+len(block)]=block
    return table,low


def pieces(r,thin,thick,rows,strips,b,c):
    active,bottom=terminals(r,thin,thick,rows,strips)
    table,lo=addresses(b)
    c.update(nodes=r["nodes"],terminal=len(active),blocks=1,bands=len(b.bands),
             rows=b.m,chunks=len(table),codes=len(b.words))
    assert b.n==r["n"] and b.m==r["m"]
    current=0
    by_id={}
    ext=r["nodes"]
    tally=0
    k=0
    for end,dest,w,h,id in active:
        assert end+b.m-w==k
        entries=[]
        end+=b.m
        while k<end:
            stop,dst,code=b.bands[current]
            assert dst==dest+b.m-(end-k) and b.words[code][0]==h+1
            assert k<stop<=end
            while not (b.start[tally]<=current<b.start[tally+1]):
                tally+=1
            start=0 if tally==0 or b.start[tally]==0 else b.bands[b.start[tally]-1][0]
            off=k-start
            while k<stop:
                epoch=b.queues[tally][off]>>16
                ptr=table[tally,off//1008]+off%1008
                width=min(stop-k,1008-off%1008)
                if b.queues[tally][off+width-1]>>16!=epoch:
                    from bisect import bisect_left
                    width=bisect_left(b.queues[tally],(epoch+1)*65536,off,off+width)-off
                assert width>0
                if not entries:
                    address=id
                else:
                    ext+=1
                    address=ext
                pack=(code<<b.bits)|(epoch<<16)
                assert b.bits>=16 and pack<1<<32 and pack&65535==0
                # An original node can have several physical pieces.
                # The old destination is for validation only.
                entries.append((address,ptr,width,pack,dest+b.m-(end-k)))
                k+=width
                off+=width
            current+=1
        by_id[id]=entries
    assert k==b.m and current==len(b.bands)
    seq=[e for id in bottom for e in by_id[id]]
    assert len(set(e[0] for e in seq))==len(seq)
    assert len(seq)-len(active)==ext-r["nodes"]
    c.update(records=len(seq),extra=len(seq)-len(b.bands),extensions=len(seq)-len(active))
    c["next_aligned"]=sum(u[0]//8==v[0]//8 for u,v in zip(seq,seq[1:]))
    c["transitions"]=len(seq)-1
    c["near128"]=sum(abs(u[0]-v[0])<128 for u,v in zip(seq,seq[1:]))
    c["packed"]=int(ext<16384 and len(lo)<=1<<19)
    c["m16"]=int(b.m>=65536)
    c["slots"]=ext+1
    c["sparse_bytes"]=8*(ext+1)
    c["larger"]=int(ext+1>r["band_cap"])
    c["above_dense"]=int(ext+1>r["bands"])
    # Queue input is always within an initialized chunk with 16 padding
    # ranks. Never use those ranks as live successors.
    proof=[]
    where=0
    for ix,(id,pos,width,pack,dst) in enumerate(seq):
        assert where==dst
        nex=seq[ix+1][0] if ix+1<len(seq) else 0
        assert 0<width<=1008 and pos%1024+width<=1008 and pos+width+15<=len(lo)
        if c["packed"]:
            value=nex|(pos<<14)|((width-1)<<33)|((pack>>16)<<48)
            assert value<1<<64
            assert (nex,pos,width,pack)==(value&16383,(value>>14)&524287,
                                           1+((value>>33)&32767),(value>>48)<<16)
        assert all(low>=0 and (low|pack)==target
                   for low,target in zip(lo[pos:pos+width],b.edges[dst:dst+width],strict=True))
        for pad in (4,8,16):
            c[f"pad{pad}"]+=(-width)%pad
            c[f"overlap{pad}"]+=max(0,pad-width)
            c[f"short{pad}"]+=int(width<=pad)
        proof.append((id,nex,pos,width,pack))
        where+=width
    assert where==b.m
    c["end_padding"]=max(0,where+15-r["edge_cap"])
    return (ext,max(p[1] for p in seq),max(p[2] for p in seq),
            sha(bytes(str(proof),"ascii")))


def main(work,out):
    out.mkdir(parents=True,exist_ok=False)
    old=p13.by_block("P3")
    p1=p13.by_block("P1")
    p5={int(r["block"]):r for r in p13.table("P5/counts") if r["rule"]=="stock"}
    trace=work/"p11.trace"
    assert sha(trace.read_bytes())==p13.table("P11/inputs")[0]["trace_sha256"]
    exposure=[]
    caps=[]
    total=Counter()
    with trace.open("rb") as f:
        place=p11.Reader(f)
        for data in inventory.blocks(work/"stock.trace",217):
            r=data[0]
            ix=r["block"]
            b=p11.Block(place,old[ix])
            c=Counter()
            high,pointer,width,digest=pieces(*data,b,c)
            assert c["terminal"]==p1[ix]["tt"]
            guaranteed=r["n"]+16+256*2*1024
            queue=c["chunks"]*2048
            tape=int(p5[ix]["stop"])
            slack=guaranteed-queue-tape-32
            assert slack>=0 and min(524288,guaranteed-queue-32)<=int(p5[ix]["limit"])
            # Upper bound, one spill id for every byte seam and each
            # possible inter-chunk or inter-epoch cut beyond that byte.
            extra=255+c["chunks"]+256*((b.m-1)>>16)
            worst=r["nodes"]+1+extra
            c["wide_bound"]=int(worst<=16384 and c["chunks"]<=512)
            c["extra_bound"]=extra
            assert c["extensions"]<=extra and c["slots"]<=worst
            for step in (8,12,16):
                c[f"fit{step}"]=int(step*c["slots"]<=slack)
                c[f"worst{step}"]=int(step*worst<=slack)
            caps.append([ix,guaranteed,queue,tape,slack,high,pointer,width,worst,r["band_cap"],digest])
            exposure.append((ix,c))
            total+=c
        assert not f.read(1) and len(exposure)==117
    keys=sorted(total)
    save(out/"counts.tsv",["block"]+keys,
         [[i]+[c[k] for k in keys] for i,c in exposure+[("total",total)]])
    save(out/"pressure.tsv","block minimum queue tape free highest_id highest_start width bound band_cap witness_sha256".split(),caps)
    print(dict(total))
    print([fn(r[i] for r in caps) for fn,i in ((min,4),(max,5),(max,6),(max,7),(max,8))])


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
