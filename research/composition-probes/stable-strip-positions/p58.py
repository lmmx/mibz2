"""P58. Check zip of ordinal A and B, past zero gaps, on original X72 cells."""
from collections import Counter,defaultdict
from pathlib import Path
import sys
import p5,p13,p18,p27,p53
from inventory import blocks
from profile import save,sha

def trace(raw,g,i,n,m):
    ns=len(raw)
    # A is emitted in L order. B may have reached the same name first.
    f=sorted(range(ns),key=lambda j:raw[j][1])
    fresh=[True,True]
    idx=[0,0]
    gs=[g,i]
    a,b,neg_a,neg_b=[],[],[],[]
    marks=bytearray(ns)
    pending=[0,0]
    c=Counter(blocks=1,S=ns,full_G=len(g),full_I=len(i))
    widths=[0]+[0]*ns
    words=[b""]*(ns+1)
    paths=defaultdict(p27.Branch)
    # Each positive gap with p strips before it discharges ordinals
    # [index,p). The first one is the S just beyond the preceding gap.
    def issue(side,j,site):
        target=ns if j==len(gs[side]) else gs[side][j].seq
        k=idx[side]
        assert k<=target
        if side==0:
            base=0 if not k else raw[k-1][0]+raw[k-1][2]
            q=k
            if j and q==ns:
                assert j==len(g) and g[j-1].end==n and base==g[j-1].start
                base=n
            elif j: # common first strip after previous positive G
                assert raw[q][0]==g[j-1].end and base==g[j-1].start
                base+=raw[q][0]-base+raw[q][2]
                q+=1
            while q<ns:
                x,_,w,_=raw[q]
                paths["shared"](x>base)
                paths[site](x>base)
                if x>base: break
                assert x==base
                base=x+w
                q+=1
            assert q==target
            if j<len(g): assert (base,n if q==ns else raw[q][0])==(g[j].start,g[j].end)
            else: assert base==n
        while k<target:
            t=f[k] if side else k
            v=marks[t]
            assert v in (0,2-side)
            marks[t]+=1+side
            if v: pending[1-side]-=1
            else: pending[side]+=1
            assert min(pending)>=0
            if side:
                b.append(t+1)
                c["B_after_A" if v else "B_first"]+=1
            else:
                a.append(t+1)
                c["A_after_B" if v else "A_first"]+=1
                widths[t+1]=raw[t][2]
                words[t+1]=bytes([raw[t][3]])
            for p,value in zip(("A","B","either"),(*pending,sum(pending))):
                c["peak_"+p]=max(c["peak_"+p],value)
            k+=1
        idx[side]=target
        fresh[side]=False

    # Initial A cursor before the first F iteration. Advance immediately
    # after a shared end or an earlier G, before issuing any next B run.
    issue(0,0,"init")
    q=j=cut=0
    u,v=g[0].start,i[0].start
    while j<len(i) or q<len(g):
        if fresh[1]: issue(1,j,"I")
        r=g[q].end if q<len(g) else n+1
        d=i[j].end if j<len(i) else n+1
        def yield_part(t,w):
            nonlocal cut
            assert w>0
            if t=="C":
                cut+=w
                c["claims"]+=1
                if neg_a and neg_b and neg_a[-1]==neg_b[-1]:
                    widths[neg_a[-1]]+=w
                    c["joined"]+=1
                    return
            id=len(widths)
            widths.append(w)
            words.append(b"")
            (a if t=="G" else neg_a).append(id)
            (b if t=="I" else neg_b).append(id)
            c[t]+=1
        if r==d:
            if u<v: yield_part("G",v-u)
            if v<u: yield_part("I",u-v)
            yield_part("C",r-max(u,v))
        elif r<d:
            yield_part("C" if u==v else "G",r-u)
        else:
            yield_part("C" if u==v else "I",d-v)
        if r>d and u==v:
            u=d
        elif d>r and u==v:
            v=r
        if r<=d:
            q+=1
            u=g[q].start if q<len(g) else n+1
            issue(0,q,"tie" if r==d else "early" if j<len(i) else "drain")
        if d<=r:
            j+=1
            v=i[j].start if j<len(i) else n+1
            fresh[1]=True
    if fresh[1]: issue(1,j,"I")
    assert idx==[ns,ns] and pending==[0,0] and set(marks)=={3}
    assert c["A_after_B"]==c["B_first"] and c["B_after_A"]==c["A_first"]
    assert c["A_first"]+c["B_first"]==ns
    ref,counts,_=p53.four(raw,n,m,g,i,"aligned")
    assert (c["G"],c["I"],c["C"],c["joined"],c["claims"])==tuple(counts[k] for k in ("G","I","C","joined","claims"))
    for axis,neg,pos in ((0,neg_a,a),(1,neg_b,b)):
        assert len(neg)+len(pos)==len(set(neg+pos))==len(ref)==len(widths)-1
        cursor=-m
        for s in (neg,pos):
            assert cursor==(-m if s is neg else 0)
            for name in s:
                cursor+=widths[name]
                edge=ref[name-1]
                assert (cursor,widths[name],words[name])==(edge[axis],edge[2],edge[3]),(axis,name,cursor,widths[name],words[name],edge)
        assert cursor==n-cut
    c["mass"]=cut
    return c,paths,sha(repr((a,b,neg_a,neg_b,widths)).encode())

def describe(b):
    return [b.n,b.scalar,b.gshare]

def positions(ns,g,axis):
    ords=[t.seq for t in g if t.seq<ns]
    sel=set(ords)
    marks=[i in sel for i in range(ns)]
    ref=p27.Branch()
    for m in marks: ref(m)
    ds=[y-x for x,y in zip([-1]+ords,ords+[ns])]
    assert sum(ds)==ns+1
    counts=Counter(positive=len(ords),trailing=int(g[-1].seq==ns),max_delta=max(ds),
                   delta_fails=int(max(ds)>4095),max_island=max(ds)-1)
    result={axis+"L":describe(ref)}
    for k in (16,32,64):
        masks=[]
        for q in range(0,ns,k):
            masks.append(sum(int(v)<<j for j,v in enumerate(marks[q:q+k])))
        counts["words"+str(k)]=len(masks)
        counts["empty"+str(k)]=masks.count(0)
        refill,skip=p27.Branch(),p27.Branch()
        out=[]
        y=0
        for t,mask in enumerate(masks):
            skip(mask==0)
            while mask:
                least=mask&-mask
                out.append(k*t+least.bit_length()-1)
                mask-=least
                refill(mask==0)
                y+=1
        assert out==ords and y==len(ords)
        for name,site in (("refill",refill),("skip",skip)):
            result[axis+str(k)+name]=describe(site)
    return counts,result

def main(w,out):
    ref={int(r["block"]):r for r in p13.table("P53/blocks") if r["rule"]=="X72"}
    rows=[]
    details=[]
    sums=Counter()
    totals=defaultdict(Counter)
    for r,thin,_,vol,sw in blocks(w/"stock.trace",217):
        raw,_=p5.endpoints(r,thin,vol,sw)
        g,i=[p18.gaps(raw,t,r["n"],r["m"]) for t in range(2)]
        c,paths,digest=trace(raw,g,i,r["n"],r["m"])
        block=r["block"]
        assert c["mass"]==int(ref[block]["removed_mass"])
        summary={name:describe(paths[name]) for name in ("shared","init","tie","early","drain")}
        for axis,seq in (("G",g),("I",i)):
            add,sites=positions(len(raw),seq,axis)
            c.update({axis+"_"+k:v for k,v in add.items()})
            summary.update(sites)
        assert summary["GL"]==summary["shared"]
        assert sum(summary[k][0] for k in ("init","tie","early","drain"))==len(raw)
        c["above_quarter"]=int(c["peak_either"]*4>len(raw))
        sums.update(c)
        rows.append((block,c,digest))
        for site,(count,sc,h) in summary.items():
            totals[site].update(n=count,scalar=sc,history=h)
            details.append([block,site,count,sc,h])
    assert sums["blocks"]==117 and sums["mass"]==8911504 and sums["joined"]==108306
    for k in sums:
        if k.startswith("peak_") or "_max_" in k: sums[k]=max(c[k] for _,c,d in rows)
    out.mkdir(parents=True)
    fields=sorted(sums)
    save(out/"summary.tsv",fields,[[sums[k] for k in fields]])
    save(out/"blocks.tsv",["block",*fields,"orders_sha256"],[[j,*[c[k] for k in fields],d] for j,c,d in rows])
    names=["site","count","scalar","history"]
    save(out/"branches.tsv",names,[[k,t["n"],t["scalar"],t["history"]] for k,t in totals.items()])
    save(out/"detail.tsv",["block",*names],details)
    print(dict(sums))

if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
