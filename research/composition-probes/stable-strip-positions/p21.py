"""Check the two chains of each byte and the carry over empty byte classes."""
from collections import Counter,defaultdict
import csv
import hashlib
from pathlib import Path
import sys

from inventory import blocks
from p5 import endpoints
from profile import save


class Decisions:
    def __init__(self,rows):
        self.value=defaultdict(lambda:1)
        self.last={}
        self.rows=rows

    def test(self,site,choice):
        outcome=bool(choice)
        state=self.value[site]
        c=self.rows[site]
        c["visits"]+=1
        c["positive"]+=outcome
        c["miss"]+=outcome!=(state>=2)
        if site in self.last:
            c["change"]+=outcome!=self.last[site]
        self.value[site]=min(3,max(0,state+1 if outcome else state-1))
        self.last[site]=outcome


def expected(raw,n,dec):
    # Compare to ordering by absolute positions on both original axes.
    views=[]
    for side,kind in ((0,"G"),(1,"I")):
        seq=[]
        at=0
        for k in sorted(range(len(raw)),key=lambda j:raw[j][side]):
            x,y,w,c=raw[k]
            start=raw[k][side]
            assert start>=at
            dec.test("stock_"+kind,start>at)
            if start>at:
                seq.append((kind,k,start-at))
            seq.append(("S",k,w,c))
            at=start+w
        if at<n:
            seq.append((kind,len(raw),n-at))
        views.append(seq)
    G=[v for v in views[0] if v[0]=="G"]
    I=[v for v in views[1] if v[0]=="I"]
    return I+views[0],G+views[1]


def append_stats(v,dist,kind,k,old):
    if old is None:
        v[kind+"_head"]+=1
    else:
        d=k-old
        assert d>=1
        v[kind+"_patch"]+=1
        dist[kind][d]+=1
        for limit in [1,4,16,32,64,128,256,512]:
            v[f"{kind}_le{limit}"]+=d<=limit


def local(strips,thin,n,tests,dist):
    # A node is identified by its kind and next strip, not by an address.
    size=len(strips)
    last=[0]*256
    body=[[] for _ in last]
    inner=[[] for _ in last]
    tails=[None]*256
    itails=[None]*256
    domain=[]
    bottom=[]
    v=Counter(blocks=1,strips=size)
    end=0
    for group in range(0,size-9,10):
        a={e[-1] for e in strips[group:group+10]}
        v["groups"]+=1
        v["unique"]+=len(a)
    for h,(x,t,w,c) in enumerate(strips):
        assert x>=end and t>=last[c] and t<=thin[c]
        g=x-end
        i=t-last[c]
        v["both" if g and i else "G" if g else "I" if i else "neither"]+=1
        v["immediate"]+=bool(h and c==strips[h-1][-1])
        tests.test("G",g)
        tests.test("I",i)
        tests.test("I_if_G" if g else "I_if_not_G",i)
        tests.test("G_if_I" if i else "G_if_not_I",g)
        tests.test("both",g and i)
        if not (g and i):
            tests.test("then_G",g)
            if not g:
                tests.test("then_I",i)
        if g:
            gap=("G",h,g)
            bottom.append(gap)
            domain.append(gap)
        s=("S",h,w,c)
        domain.append(s)
        if i:
            gap=("I",h,i)
            inner[c].append(gap)
            body[c].append(gap)
            append_stats(v,dist,"I",h,itails[c])
            itails[c]=h
        body[c].append(s)
        append_stats(v,dist,"S",h,tails[c])
        tails[c]=h
        end=x+w
        last[c]=t
    if end<n:
        domain.append(("G",size,n-end))
        bottom.append(domain[-1])
    top=[]
    carry=0
    for c,words in enumerate(body):
        tests.test("present",words)
        if not words:
            carry+=thin[c]
            v["inactive"]+=1
            v["thin_only"]+=thin[c]>0
            continue
        v["active"]+=1
        tests.test("carry",carry)
        if carry:
            has_gap=bool(inner[c]) and inner[c][0]==words[0]
            tests.test("extend",has_gap)
            if has_gap:
                tag,h,w=words[0]
                assert tag=="I"
                words[0]=inner[c][0]=(tag,h,w+carry)
                v["extend"]+=1
            else:
                assert words[0][0]=="S"
                gap=("I",words[0][1],carry)
                words.insert(0,gap)
                inner[c].insert(0,gap)
                v["create"]+=1
        else:
            v["ready"]+=1
        top.extend(inner[c])
        bottom.extend(words)
        carry=thin[c]-last[c]
    if carry:
        top.append(("I",size,carry))
        bottom.append(top[-1])
        v["trailing"]+=1
    top.extend(domain)
    return (top,bottom),v


def main(trace,out):
    out.mkdir(parents=True,exist_ok=False)
    site=defaultdict(Counter)
    dist=defaultdict(Counter)
    cases=[]
    for r,thin,thick,rows,strips in blocks(trace,217):
        raw,_=endpoints(r,thin,rows,strips)
        tests=Decisions(site)
        reference=expected(raw,r["n"],tests)
        chains,v=local(strips,thin,r["n"],tests,dist)
        assert reference==chains
        assert len(chains[0])==len(chains[1])==r["nodes"]
        # A sentinel at the start and end fixes both link halves.
        assert len(set(chains[0]))==r["nodes"] and set(chains[0])==set(chains[1])
        assert v["active"]==sum(t>0 for t in thick)==v["S_head"]
        assert sum(x[2] for x in chains[0])==r["m"]+r["n"]
        assert sum(x[2] for x in chains[0] if x[0]=="I")==r["m"]
        assert sum(x[2] for x in chains[1] if x[0]=="G")==r["m"]
        assert v["active"]==v["create"]+v["extend"]+v["ready"]
        v["nodes"]=len(chains[0])
        v["width_decision"]=max(e[2] for e in chains[0])>32768
        assert v["width_decision"]==r["spirals"]
        sig=hashlib.sha256(repr(chains).encode("ascii")).hexdigest()
        cases.append((r["block"],v,sig))
    assert len(cases)==117
    totals=sum((v for b,v,sig in cases),Counter())
    fields=sorted(set().union(*(set(v) for b,v,sig in cases)))
    save(out/"chains.tsv",["block",*fields,"ordered_sha256"],
         [[b,*[v[k] for k in fields],sig] for b,v,sig in cases+[("total",totals,"-")]])
    save(out/"distance.tsv",["strips","S","I"],
         [[d,dist["S"][d],dist["I"][d]] for d in sorted(set(dist["S"])|set(dist["I"]))])
    with (Path(__file__).parent/"results/P6/parts.tsv").open() as f:
        actual={(r["layout"],r["region"]):int(r["Bcm"]) for r in csv.DictReader(f,delimiter="\t")
                if r["region"] in ("G","I")}
    rows=[]
    for tag,v in sorted(site.items()):
        rows.append([tag,v["visits"],v["positive"],v["change"],v["miss"],
                     *[actual.get((l,tag.removeprefix("stock_")),"-") if tag.startswith("stock_")
                       else "-" for l in "DJ"]])
    save(out/"branches.tsv","predicate visits positive changes estimate actual_D actual_J".split(),rows)
    variants=[]
    for t,branches in (("stock","stock_G stock_I"),("independent","G I"),
                        ("G_first","G I_if_G I_if_not_G"),("I_first","I G_if_I G_if_not_I"),
                        ("both_first","both then_G then_I"),("seams","present carry extend")):
        v=sum((site[x] for x in branches.split()),Counter())
        variants.append([t,v["visits"],v["positive"],v["change"],v["miss"]])
    save(out/"variants.tsv","variant visits positive changes estimate".split(),variants)
    print(dict(sorted(totals.items())))
    print(variants)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
