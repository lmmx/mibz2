"""P54. Conditional work only for ordered real gap occurrences."""
from pathlib import Path
from collections import Counter,defaultdict
import sys
import p5,p13,p18,p27,p53
from inventory import blocks
from profile import save

MODES=("G_first","I_first","equality","start","exact","overlap")

def classify(g,i,rule,ns):
    # One row when both cursors are live. Direction alone tells which
    # current gap(s) advance. The row stores no code or timing history.
    out=[]
    emitted=[]
    q=j=0
    x,y=g[0].start,i[0].start
    both=False
    old="."
    counters=Counter(blocks=1)
    while q<len(g) and j<len(i):
        a,b=g[q].end,i[j].end
        cmp=(a>b)-(a<b)
        lr=(x>y)-(x<y)
        disjoint=a<=y or b<=x
        pair=(x==y or a==b) if rule=="X72" else not disjoint
        extension=old=="C" and pair and x==y
        assert extension==(both and x==y)
        if pair:
            if x<y: emitted.append(("G",x,y,q,j))
            if y<x: emitted.append(("I",y,x,q,j))
            emitted.append(("C",max(x,y),min(a,b),q,j))
            old="C"
            counters["common"]+=1
            counters["extensions"]+=extension
        elif cmp<0:
            emitted.append(("G",x,a,q,j))
            old="G"
        else:
            assert cmp>0
            emitted.append(("I",y,b,q,j))
            old="I"
        both=a==b
        counters["left"]+=lr<0 and pair
        counters["right"]+=lr>0 and pair
        counters["aligned_start"]+=not lr
        counters["same_end"]+=both
        counters["exact"]+=not lr and not cmp
        counters["disjoint"]+=disjoint
        counters["trials"]+=1
        out.append((cmp,lr,disjoint,pair,extension))
        if cmp<=0:
            q+=1
            if q<len(g): x=g[q].start
        elif pair:
            x=b
        if cmp>=0:
            j+=1
            if j<len(i): y=i[j].start
        elif pair:
            y=a
    ng=len(g)-q
    ni=len(i)-j
    counters["drain_G"]=ng
    counters["drain_I"]=ni
    while q<len(g):
        emitted.append(("G",x,g[q].end,q,j))
        q+=1
        if q<len(g): x=g[q].start
    while j<len(i):
        emitted.append(("I",y,i[j].end,q,j))
        j+=1
        if j<len(i): y=i[j].start
    assert list(p53.events(g,i,ns,"gi" if rule=="X71" else "aligned"))==emitted
    return out,ng,ni,counters


def predict(rows,ng,ni,arm,mode):
    model=defaultdict(p27.Branch)
    full=arm=="X71"
    def ternary(site,value,first):
        model[site](value==first)
        if value!=first:
            # Branch on the equality except if tested first.
            model[site+"x"](value==(0 if first else -1))
    for cmp,lr,d,pair,cont in rows:
        case=str(cmp)
        if mode=="exact":
            model["exact"](lr==0 and cmp==0)
            if lr or cmp:
                ternary("direction",cmp,-1)
                if cmp==0:
                    assert lr!=0
                    model["nonzero"](lr<0)
                elif full:
                    model["disjoint"+case](d)
                    if not d: ternary("order"+case,lr,0)
                else:
                    model["same"+case](lr==0)
        elif mode=="overlap":
            # No coordinate can be disjoint in both directions.
            model["single"](d)
            if d:
                model["earlier"](cmp<0)
            else:
                ternary("direction",cmp,0)
                if full or not cmp: ternary("order"+case,lr,0)
                else: model["same"+case](lr==0)
        elif mode=="start":
            ternary("begins",lr,0)
            if full and lr:
                model["disjoint"+str(lr)](d)
            if not (full and d):
                ternary("direction"+str(lr),cmp,0)
        else:
            ternary("direction",cmp,{"G_first":-1,"I_first":1,"equality":0}[mode])
            if not cmp:
                ternary("order0",lr,0)
            elif full:
                model["disjoint"+case](d)
                if not d: ternary("order"+case,lr,0)
            else:
                model["same"+case](lr==0)
        if pair:
            model["!common"](cont)
            if not lr:
                model["!same"](cont)
                model["%"+case](cont)
                # A pending equal-end C can be tested at the following
                # row for the same start, before looking at any end.
        model["!advance"](cmp<=0)
        if cmp<=0: model["!consume"](cmp==0)
        model["!advance2"](cmp>=0)
        if cmp>=0: model["!consume2"](cmp==0)
    pending=False
    for cmp,lr,d,pair,cont in rows:
        if pending:
            model["!next"](lr==0)
        pending=not cmp
    if pending: model["!next"](False)
    for _ in rows: model["!live"](True)
    # A predicate on G exhaustion when driving by I, then a G drain.
    for _ in range(ni): model["!live"](False)
    for _ in range(ng): model["!tail"](True)
    model["!tail"](False)
    c=Counter()
    for stat,suffix in (("n","_n"),("scalar",""),("gshare","_h")):
        def one(label):
            return getattr(model["!"+label],stat)
        base=sum(getattr(v,stat) for t,v in model.items() if t[0] not in "!%")
        split=sum(getattr(v,stat) for t,v in model.items() if t.startswith("%"))
        c["tree"+suffix]=base
        c["last"+suffix]=one("live")+one("tail")
        c["advance_G"+suffix]=one("advance")+one("consume")
        c["advance_I"+suffix]=one("advance2")+one("consume2")
        for mark in ("common","same","next","split"):
            cost=split if mark=="split" else one(mark)
            c[mark+suffix]=cost
            c["total_"+mark+suffix]=base+cost+c["last"+suffix]
    c["sites"]=sum(1 for t,b in model.items() if t[0] not in "!%" and b.n)
    return c


def main(w,out):
    groups=defaultdict(Counter)
    counts=defaultdict(Counter)
    detail=[]
    for r,thin,_,vol,sw in blocks(w/"stock.trace",217):
        raw,_=p5.endpoints(r,thin,vol,sw)
        g,i=[p18.gaps(raw,t,r["n"],r["m"]) for t in range(2)]
        for k in ("X71","X72"):
            data,ng,ni,meta=classify(g,i,k,len(raw))
            counts[k].update(meta)
            for mode in MODES:
                c=predict(data,ng,ni,k,mode)
                groups[k,mode].update(c)
                detail.append((r["block"],k,mode,c))
    out.mkdir(parents=True)
    fields=sorted({t for c in counts.values() for t in c})
    save(out/"geometry.tsv",["rule",*fields],[[k,*[v[t] for t in fields]] for k,v in counts.items()])
    for k,c in counts.items():
        assert c["extensions"]==108306 and c["common"]==(217763 if k=="X71" else 187809)
        print(k,dict(c))
    hdr=["rule","order"]
    fields=sorted({t for c in groups.values() for t in c})
    save(out/"summary.tsv",[*hdr,*fields],[[*k,*[v[t] for t in fields]] for k,v in groups.items()])
    save(out/"blocks.tsv",["block",*hdr,*fields],[[b,k,o,*[c[t] for t in fields]] for b,k,o,c in detail])
    for k,c in groups.items():
        print(*k,*(c[t] for t in ("tree","last","common","same","split","next","total_split","total_split_h","advance_G")))
if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
