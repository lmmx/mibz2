"""P71. Keep the original occurrence ids through the exact strict and equal updates."""
from collections import Counter,defaultdict
from pathlib import Path
import sys

import p5,p8,p13,p18,p53
from inventory import blocks
from profile import save,sha


def setup(r,raw):
    n,m=r['n'],r['m']
    g,i=[p18.gaps(raw,t,n,m) for t in (0,1)]
    edges,c,_=p53.four(raw,n,m,g,i,'aligned')
    return edges,n-c["removed_mass"],c


def orders(edges,m,span):
    prev=[]
    succ=[]
    roots=[]
    for t in (0,1):
        order=sorted(range(1,len(edges)+1),key=lambda j:edges[j-1][t])
        neg=[j for j in order if edges[j-1][t]<=0]
        a,b=[None]*(len(edges)+1),[None]*(len(edges)+1)
        d=-m
        for j in order:
            d+=edges[j-1][2]
            assert d==edges[j-1][t]
        assert d==span
        for u,v in zip([0]+order,order+[0]):
            a[v]=u
            b[u]=v
        prev.append(a)
        succ.append(b)
        roots.append(neg)
    return prev,succ,roots


def run(edges,m,span):
    prev,succ,roots=orders(edges,m,span)
    widths=[0]+[e[2] for e in edges]
    words=[b'']+[e[3] for e in edges]
    hits=[]
    def connect(t,u,v):
        succ[t][u]=v
        prev[t][v]=u
    def pop(t,u):
        assert not succ[t][u]
        connect(t,prev[t][u],0)
    def insert(t,u,v):
        connect(t,v,succ[t][u])
        connect(t,u,v)
    steps=equal=0
    while span:
        x,y=prev[0][0],prev[1][0]
        assert x and y and x!=y
        a,b=widths[x],widths[y]
        w=min(a,b)
        assert 0<w<=span
        wx,wy=words[x],words[y]
        if wx and wy: hits.append((span,w,wx,wy))
        word=wx+wy
        span-=w
        steps+=1
        if a<b:
            pop(0,x)
            insert(0,y,x)
            widths[y]-=w
            words[x]=word
        elif a>b:
            pop(1,y)
            insert(1,x,y)
            widths[x]-=w
            words[y]=word
        else:
            equal+=1
            pop(0,x)
            connect(0,prev[0][y],x)
            connect(0,x,succ[0][y])
            pop(1,y)
            words[x]=word
    seq=[]
    for t in (0,1):
        chain=[]
        j=0
        while succ[t][j]:
            assert prev[t][succ[t][j]]==j and len(chain)<len(edges)
            j=succ[t][j]
            chain.append(j)
        assert prev[t][0]==j and sum(widths[q] for q in chain)==m
        seq.append(chain)
    assert sorted(seq[0])==sorted(seq[1])
    assert len(seq[0])==len(edges)-equal
    return seq,roots,widths,words,steps,hits


def groups(edges,m,t,seq,roots,widths):
    k=0
    d=0
    for j in roots[t]:
        start=d
        stop=m+edges[j-1][t]
        assert start+edges[j-1][2]==stop
        lo=k
        while d<stop:
            d+=widths[seq[t][k]]
            k+=1
        assert d==stop and k>lo
        yield j,start,seq[t][lo:k]
    assert d==m and k==len(seq[t])


def trial(r,raw,thin,ref):
    m=r["m"]
    edges,span,birth=setup(r,raw)
    seq,roots,widths,words,steps,hits=run(edges,m,span)
    pcs,log=[],[]
    final,_=p5.induction(edges,span,m,thin,r["n"],pcs,log)
    assert hits==[v[:4] for v in log if v[2] and v[3]]
    assert sha(repr(hits).encode())==ref["projected_tape_sha256"]
    assert final["steps"]==steps==int(ref["steps"])
    assert final["put"]==len(hits)==int(ref["puts"])
    assert len(edges)==int(ref["nodes"])
    for field in ("C","G","I","negA","negB","S","joined"):
        assert birth[field]==int(ref[field])
    c=Counter(blocks=1,steps=steps,puts=len(hits),terminals=len(seq[0]),nodes=len(edges))
    proof=[{},{}]
    for t in (0,1):
        v=0
        for j in seq[t]:
            assert j not in proof[t]
            proof[t][j]=v
            v+=widths[j]
    now=[(proof[0][j],proof[1][j],widths[j],words[j]) for j in seq[0]]
    assert now==pcs and len(p8.seal(now,thin))==int(ref["bands"])
    hist=Counter()
    witness=[]
    for t in (0,1):
        for j,start,group in groups(edges,m,t,seq,roots,widths):
            x,y,w,_=edges[j-1]
            kind="C" if max(x,y)<=0 else "IG"[t]
            length=len(group)
            survives=j in proof[t]
            match=group[0]==j
            if kind=='C':
                assert match and length==1 and words[j]==b''
                if not t: continue
            if t==1:
                assert match,(r['block'],j,edges[j-1],group[0],start)
            if not match and not witness:
                witness=[r["block"],j,x,y,w,start,group[0],widths[group[0]],length]
            c[kind]+=1
            c[kind+"_gone"]+=int(not survives)
            c[kind+"_changed"]+=int(not match)
            c[kind+"_unsplit"]+=int(length==1)
            c[kind+"_pieces"]+=length
            hist[kind,length]+=1
            if t!=1: continue
            assert proof[1][j]==start
            c["blind"]+=length*(length-1)//2
            if length==1: continue
            at=min(range(length),key=lambda k:proof[0][group[k]])
            c["multi"]+=1
            c["multi_pieces"]+=length
            c["first_root"]+=int(at==0)
            c["first_last"]+=int(at==length-1)
            c["first_back"]+=at
            c["first_forward"]+=length-1-at
            c["serial_top"]+=sum(proof[0][u]+widths[u]==proof[0][v] for u,v in zip(group,group[1:]))
            c["reverse_top"]+=sum(proof[0][v]+widths[v]==proof[0][u] for u,v in zip(group,group[1:]))
    assert c["multi_pieces"]+c["C"]+c["G_unsplit"]==c["terminals"]
    assert c["first_back"]+c["first_forward"]==c["terminals"]-c["C"]-c["G"]
    return c,hist,witness,sha(repr(now).encode())


def main(inp,out):
    refs={int(r["block"]):r for r in p13.table("P53/blocks") if r["rule"]=="X72"}
    rows=[]
    total=Counter()
    hist=Counter()
    first=[]
    for r,thin,_,rows0,strips in blocks(inp,217):
        raw,_=p5.endpoints(r,thin,rows0,strips)
        c,h,w,digest=trial(r,raw,thin,refs[r["block"]])
        rows.append((r["block"],c,digest))
        total.update(c)
        hist.update(h)
        if w and not first: first.append(w)
    assert total['blocks']==117 and total['G']==101221 and total['C']==79503
    out.mkdir(parents=True)
    fields=sorted(total)
    save(out/"blocks.tsv",["block",*fields,"pieces_sha256"],[[i,*[c[k] for k in fields],d] for i,c,d in rows])
    save(out/"summary.tsv",fields,[[total[k] for k in fields]])
    save(out/"lengths.tsv",["source","size","roots"],[[*k,v] for k,v in sorted(hist.items())])
    save(out/"loss.tsv","block id x y width start now new_width pieces".split(),first)
    print(dict(total))


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
