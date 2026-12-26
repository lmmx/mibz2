"""P62. Four-word tickets and the high-water proof using existing P60 models."""
from collections import Counter
from pathlib import Path
import csv,subprocess,sys,tempfile
import p5,p13,p18,p39,p55,p60,p61
from inventory import blocks
from profile import save,sha
ROOT=Path(__file__).resolve().parent

def tickets(raw,n,m):
    ns=len(raw)
    g,i=[p18.gaps(raw,t,n,m) for t in range(2)]
    ops,last=p55.order(raw,g,i,"X72")
    seq=p60.advance(ops,raw,g,i)
    most=3*ns+3
    def link(p):
        return p|((p+1 if p<ns else 0)<<16)
    # Both guides are speculative, including the slot at a zero G.
    words=[None]*(ns+1)
    paired=[None]*(ns+1)
    k=x=0
    for p,(r,_,w,_) in enumerate(raw):
        assert k<=p<ns
        words[k]=(x,r,p,link(p))
        paired[k]=(r,p<<16|r-x)
        k+=int(x<r)
        x=r+w
    a=Counter(cases=1,offered=ns,committed=k)
    if x<n:
        words[k]=(x,n,ns,link(ns))
        paired[k]=(n,ns<<16|n-x)
        a["tail"]+=1
        k+=1
    assert k==len(g)
    # Run both link calculations at once. Mark each slot in the
    # shared suffix as overwritten to force a read-before-use check.
    chain=[ns|1<<16]+[p|((p+2 if p+1<ns else 0)<<16) for p in range(ns)]
    checked=chain[:]
    low=65535
    read=0
    slack=ns+1
    now=0
    for op,id,q,pred,succ in seq:
        if op==0:
            assert id==read
            begin,end,p,top=words[id]
            r,bits=paired[id]
            pred2=bits>>16
            assert (begin,end,p,top)==(r-(bits&low),r,pred2,link(pred2))
            assert (g[id].start,g[id].end,g[id].seq)==(begin,end,p)
            now=id
            read+=1
        if op not in (1,2,3): continue
        assert id==len(chain)
        margin=2*(ns+1)+read-id-1
        assert margin>=0 and id<most
        slack=min(slack,margin)
        if id>=2*(ns+1):
            t=id-2*(ns+1)
            assert t<read
            words[t]=None
        if op!=1:
            chain.append(0)
            checked.append(0)
        else:
            assert q-1==now and top==pred|succ<<16
            chain.append(top)
            checked.append(pred|(checked[pred]&~low))
            chain[p]=(chain[p]&low)|(id<<16)
            right=top>>16
            assert chain[right]&low==p
            chain[right]^=id^p
            checked[pred]=(checked[pred]&low)|(id<<16)
            checked[succ]=(checked[succ]&~low)|id
            assert chain[id]==checked[id] and chain[p]==checked[p] and chain[right]==checked[right]
            a["insert"]+=1
    assert read==k and len(chain)==last+1 and chain==checked
    a["touch"]=int(not slack)
    a["minimum"]=slack
    a["maximum"]=last+1
    return a

def main(w,out):
    def read():
        for r,thin,_,v,sw in blocks(w/"stock.trace",217):
            raw,_=p5.endpoints(r,thin,v,sw)
            yield raw,r["n"],r["m"]
    tests=[]
    for mode,batch in (("train",read()),("small",p61.small())):
        totals=Counter()
        low,high=65536,0
        for args in batch:
            c=tickets(*args)
            totals.update(c)
            low=min(low,c["minimum"])
            high=max(high,c["maximum"])
        totals.update(minimum=low-totals["minimum"],maximum=high-totals["maximum"])
        print(mode,dict(totals))
        tests.append((mode,totals))
    assert tests[1][1]["minimum"]==0
    with tempfile.TemporaryDirectory() as tmp:
        t=Path(tmp)
        p39.records(w,t/"in")
        p60.record(w,t/"events")
        prefix=(ROOT/"p39_cache.rs").read_text().split('    println!("mode')[0]
        prefix=prefix.replace("fn main() {","fn original() -> Vec<Block> {")+"    data\n}\n"
        code=(ROOT/"p26_cache.rs").read_text().split("fn model(")[0]+prefix
        code+=(ROOT/"p55_cache.rs").read_text().split("fn main()")[0]
        last=(ROOT/"p60_cache.rs").read_text()
        last=last.replace('"eager3" | "commit3" => 12,','"eager3" | "commit3" => 12,\n        "eager4" | "commit4" => 16,')
        lo=last.index('            for mode in [')
        hi=last.index("                let mut total",lo)
        last=last[:lo]+'''            for mode in ["base", "eager4", "commit4"] {
'''+last[hi:]
        code+=last
        (t/"audit.rs").write_text(code)
        print(sha(code.encode()),sha((t/"events").read_bytes()))
        subprocess.run(["rustc","-Dwarnings","--edition","2021","-O",str(t/"audit.rs"),"-o",str(t/"audit")],check=True)
        raw=subprocess.check_output([str(t/"audit"),str(t/"in"),str(t/"events")],text=True)
    base={(r["align"],r["warm"]):r for r in p13.table("P60/cache") if r["mode"]=="base"}
    sums=[]
    for v in csv.DictReader(raw.splitlines(),delimiter="\t"):
        old=base[v["align"],v["warm"]]
        if v["mode"]=="base": assert v==old
        def cost(v):
            return sum(int(v[k+end])*scale for k in ("L","F","D") for end,scale in (("1",1),("2",4)))
        sums.append([v["mode"],v["align"],v["warm"],cost(v)-cost(old)])
    print(sums)
    out.mkdir(parents=True)
    names=sorted(set().union(*(set(t) for k,t in tests)))
    save(out/"proof.tsv",["panel",*names],[[k,*[v[t] for t in names]] for k,v in tests])
    (out/"cache.tsv").write_text(raw)
    save(out/"delta.tsv",["mode","align","warm","U"],sums)

if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
