"""P53. Prove the four lists by raw events. No decoder routines or allocation changes."""
from collections import Counter,defaultdict
from pathlib import Path
import sys
import p5,p8,p13,p18,p43,p45
from inventory import blocks
from profile import save,sha

def events(g,i,ns,mode):
    # A G descriptor is only consumed on a positive I or at the final drain.
    # Its L insertion position is neither an S id in F order nor a rank.
    q=0
    a=g[0].start
    for j,z in enumerate(i):
        b=z.start
        d=z.end
        while b<d:
            if q==len(g):
                yield "I",b,d,q,j
                break
            c=g[q].end
            raw_pair=(g[q].start==z.start or c==d)
            assert raw_pair==(a==b or c==d)
            if mode=="aligned" and not raw_pair:
                if c<d:
                    yield "G",a,c,q,j
                    q+=1
                    if q!=len(g):
                        a=g[q].start
                    continue
                yield "I",b,d,q,j
                break
            if a<b:
                yield "G",a,min(b,c),q,j
            elif b<a:
                yield "I",b,min(a,d),q,j
            if max(a,b)<min(c,d):
                yield "C",max(a,b),min(c,d),q,j
            if c<=d:
                q+=1
                if q!=len(g):
                    a=g[q].start
            else:
                a=max(a,d)
            if d<=c:
                break
            b=max(b,c)
    while q<len(g):
        yield "G",a,g[q].end,q,len(i)
        q+=1
        if q!=len(g):
            a=g[q].start


def four(raw,n,m,g,i,mode):
    events_now=list(events(g,i,len(raw),mode))
    # Positive A insertions between adjacent S; positive B appends after
    # the last F arrival. Keep both sequences explicit in this audit.
    ns=len(raw)
    posA=[[] for _ in range(ns+1)]
    posB=[]
    negA=[]
    negB=[]
    c=Counter(blocks=1,S=ns,G0=len(g),I0=len(i))
    tc=[0]+[s[2] for s in raw]
    word=[b""]+[bytes([s[3]]) for s in raw]
    arr=sorted(range(1,ns+1),key=lambda u:raw[u-1][1])
    k=0
    common=[]
    last_c=None
    current_g=current_i=-1
    for t,l,h,u,v in events_now:
        assert l<h<=n
        # Remaining G after the terminal tail are drained when no
        # more S installations are pending.
        stop=ns if v==len(i) else i[v].seq
        while k<stop:
            posB.append(arr[k])
            k+=1
        assert k==stop
        if t=="C":
            common.append((l,h,u,v,g[u].start==i[v].start and g[u].end==i[v].end))
            if negA and negB and negA[-1]==negB[-1]:
                assert last_c is not None
                last_end,old_g,old_i=last_c
                c["touching_extensions"]+=last_end==l
                assert last_end<l and old_g+1==u and old_i+1==v
                tc[negA[-1]]+=h-l
                c["joined"]+=1
                last_c=h,u,v
                continue
            last_c=h,u,v
        code=len(tc)
        tc.append(h-l)
        word.append(b"")
        c[t]+=1
        if t=="G":
            p=g[u].seq
            assert 0<=p<=ns
            c["repeat_G"]+=u==current_g
            c["insert_at_head"]+=p==0
            c["insert_at_tail"]+=p==ns
            assert (u==current_g)==bool(posA[p])
            posA[p].append(code)
            current_g=u
        else:
            negA.append(code)
        if t=="I":
            c["repeat_I"]+=v==current_i
            posB.append(code)
            current_i=v
        else:
            negB.append(code)
    posB+=arr[k:]
    posA=[t for j in range(ns+1) for t in ([j] if j else [])+posA[j]]
    assert not (set(posA)&set(negA) or set(posB)&set(negB))
    assert set(posA+negA)==set(posB+negB)==set(range(1,len(tc)))
    assert len(posA)+len(negA)==len(posB)+len(negB)==len(tc)-1
    cuts=sum(h-l for l,h,*_ in common)
    ends=[]
    for neg,pos in ((negA,posA),(negB,posB)):
        coord=-m
        out=[None]*len(tc)
        for x in neg:
            coord+=tc[x]
            out[x]=coord
        assert coord==0
        for x in pos:
            coord+=tc[x]
            out[x]=coord
        assert coord==n-cuts
        ends.append(out)
    # Id order on its own has no rank meaning. Derive the projected
    # permutation only from the four independent append sequences.
    actual=[(ends[0][z],ends[1][z],tc[z],word[z]) for z in range(1,len(tc))]
    c.update(nodes=len(actual),removed_mass=cuts,claims=len(common),maximum=max(tc),
             posA=len(posA),posB=len(posB),negA=len(negA),negB=len(negB),
             original_width=max([r[2] for r in raw]+[b.end-b.start for b in g+i]))
    return actual,c,common


def assess(r,thin,raw,ref):
    m,n,ns=r["m"],r["n"],len(raw)
    pre=p43.prepare(raw,n,m)
    g,i=pre[0]
    # Compare the original widths at the original positions. Every
    # certificate is conditional on narrow, not just max after projection.
    _,old_edges,_=p43.project(raw,n,((g,i),[],[]),"gi")
    old=[]
    result=[]
    counts,_=p5.induction(old_edges,n,m,thin,n,result,old)
    original=p8.seal(result,thin)
    expect=[v[:4] for v in old if v[2] and v[3]]
    for mode,key in (("gi","X71"),("aligned","X72")):
        actual,c,common=four(raw,n,m,g,i,mode)
        selected=p45.choose(pre,mode)
        assert common==selected[1]
        at,other,meta=p43.project(raw,n,selected,"gi")
        joint,proof,_=p45.groups(selected,32768)
        known=joint+other[len(common):]
        for t in (0,1):
            assert sorted(known,key=lambda x:x[t])==sorted(actual,key=lambda x:x[t])
        assert c["claims"]==proof["common"] and c["joined"]==proof["extend"]
        now=[]
        calls=[]
        finish,_=p5.induction(actual,at(n),m,thin,n,now,calls)
        assert sha(repr(now).encode())==ref[r["block"],mode]["pieces_sha256"]
        paired=[(at(d),w,a,b) for d,w,a,b in expect]
        assert paired==[v[:4] for v in calls if v[2] and v[3]]
        p45.both_orders(result,now)
        split=p8.seal(now,thin)
        p8.check(original,split)
        assert p8.cuts(original)[0]==p8.cuts(split)[0]
        assert c["original_width"]==max(e[2] for e in old_edges)
        assert (c["maximum"]<=32768 and c["original_width"]<=32768 and c["nodes"]<65535)
        assert finish["put"]==counts["put"] and finish["steps"]+c["claims"]==r["steps"]
        c.update(puts=finish["put"],steps=finish["steps"],bands=len(split),
                 stop=256+finish["put_bytes"]+finish["prefix"])
        # A dummy positive B sentinel is counted in addition to cell 0.
        fresh=max(m,17*ns+12)
        available=fresh-5*ns
        used=c["nodes"]+2
        assert used<=ns+2*(len(g)+len(i))+2<=5*ns+6
        c["old"]=used<=3*ns+3
        for d in (2,3):
            space=available-d*(ns+1)
            assert space>=4*ns
            c[f"actual{d}"]=space>=4*used
            c[f"all{d}"]=space>=4*(5*ns+6)
            c[f"bounded{d}"]=space>=4*(ns+2*(len(g)+ns+1)+2)
            c[f"slack{d}"]=space-4*used
        yield key,c,sha(repr(paired).encode())


def main(w,out):
    ref={(int(r["block"]),r["rule"]):r for r in p13.table("P45/blocks")}
    items=[]
    counts=defaultdict(Counter)
    for r,thin,_,v,sw in blocks(w/"stock.trace",217):
        raw,_=p5.endpoints(r,thin,v,sw)
        for key,c,digest in assess(r,thin,raw,ref):
            items.append((r["block"],key,c,digest))
            counts[key].update(c)
    out.mkdir(parents=True)
    fields=sorted({k for v in counts.values() for k in v})
    for key,c in counts.items():
        assert c["blocks"]==117 and c["puts"]==809619
        for t,op in (("maximum",max),("original_width",max),("slack2",min),("slack3",min)):
            c[t]=op(int(row[t]) for b,k,row,d in items if k==key)
        print(key,dict(c))
    save(out/"summary.tsv",["rule",*fields],[[k,*[v[t] for t in fields]] for k,v in counts.items()])
    save(out/"blocks.tsv",["block","rule",*fields,"projected_tape_sha256"],
         [[b,k,*[v[t] for t in fields],d] for b,k,v,d in items])

if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
