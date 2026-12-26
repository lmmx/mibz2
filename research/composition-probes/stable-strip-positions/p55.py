"""P55. P53 event trace only, with the P39 nominal addresses."""
from collections import Counter
from pathlib import Path
import csv,struct,subprocess,sys,tempfile
import p5,p13,p18,p39,p53
from inventory import blocks
from profile import save,sha

ROOT=Path(__file__).resolve().parent
MODES=["inner2","inner3","inner4","tail","after","ordinal","raw"]

def order(raw,g,i,mode):
    ns=len(raw)
    seq=sorted(range(ns),key=lambda j:raw[j][1])
    k=q=last_common=0
    last=ns
    current=0
    last_g=-1
    prev=0
    ops=[]
    def emit_S():
        ops.append((5,seq[k]+1,k,0,0))
    def read_S():
        if k<ns: ops.append((6,k,0,0,0))
    read_S()
    full=mode=="X71"
    old="."
    for kind,l,h,u,v in p53.events(g,i,ns,"gi" if full else "aligned"):
        target=ns if v==len(i) else i[v].seq
        while k<target:
            emit_S()
            k+=1
            read_S()
        assert k==target
        # Read current until the next G or exhaustion. No credit for
        # an overwritten guide. The current descriptor is held.
        if u<len(g) and q==u:
            ops.append((0,q,g[q].seq,0,0))
            q+=1
        assert q==min(u+1,len(g))
        if kind=="C" and old=="C":
            ops.append((4,last_common,q,0,0))
        else:
            last+=1
            if kind=="G":
                p=g[u].seq
                pred=prev if u==last_g else p
                ops.append((1,last,q,pred,p+1 if p<ns else 0))
                prev=last
                last_g=u
            else:
                op=2 if kind=="I" else 3
                ops.append((op,last,q,0,0))
                if op==3: last_common=last
        old=kind
    while k<ns:
        emit_S()
        k+=1
        read_S()
    assert q==len(g)
    return ops,last


def record(w,p):
    totals={}
    ref={(int(r["block"]),r["rule"]):r for r in p13.table("P53/blocks")}
    with p.open("wb") as f:
        for r,thin,_,v,sw in blocks(w/"stock.trace",217):
            raw,_=p5.endpoints(r,thin,v,sw)
            g,i=[p18.gaps(raw,t,r["n"],r["m"]) for t in range(2)]
            for rule in ("X71","X72"):
                ops,last=order(raw,g,i,rule)
                check=ref[r["block"],rule]
                c=Counter(a[0] for a in ops)
                assert c==Counter({j:int(check[k]) for j,k in enumerate(("G0","G","I","C","joined","S","S"))})
                assert int(check["nodes"])==last
                totals.setdefault(rule,Counter()).update(c)
                f.write(struct.pack("<3I",len(ops),last,len(g)))
                f.write(b"".join(struct.pack("<5I",*a) for a in ops))
    for k in totals: print(k,totals[k])


def main(w,out):
    with tempfile.TemporaryDirectory() as td:
        t=Path(td)
        p39.records(w,t/"in")
        record(w,t/"events")
        prefix=(ROOT/"p39_cache.rs").read_text().split('    println!("mode')[0]
        prefix=prefix.replace("fn main() {","fn original() -> Vec<Block> {")+"    data\n}\n"
        text=(ROOT/"p26_cache.rs").read_text().split("fn model(")[0]+prefix+(ROOT/"p55_cache.rs").read_text()
        (t/"audit.rs").write_text(text)
        print(sha(text.encode()),sha((t/"events").read_bytes()))
        subprocess.run(["rustc","-Dwarnings","--edition","2021","-O",str(t/"audit.rs"),"-o",str(t/"audit")],check=True)
        raw=subprocess.check_output([str(t/"audit"),str(t/"in"),str(t/"events")],text=True)
    out.mkdir(parents=True)
    (out/"cache.tsv").write_text(raw)
    control={(v["align"],v["warm"]):v for v in p13.table("P50/cache") if v["mode"]=="base" and v["eager"]=="0"}
    results=list(csv.DictReader(raw.splitlines(),delimiter="\t"))
    summary=[]
    for rule in ("X71","X72"):
        for mode in MODES:
            for warm in ("0","1"):
                group=[v for v in results if v["rule"]==rule and v["mode"]==mode and v["warm"]==warm]
                assert len(group)==3
                eligible,={int(v["eligible"]) for v in group}
                slack,={int(v["slack"]) for v in group}
                if mode!="after" and rule=="X72": assert eligible==117 and slack>=0
                cost=Counter()
                for v in group:
                    old=control[v["align"],warm]
                    for k in ("L","F","D"):
                        for suffix,mul in (("1",1),("2",4)):
                            field=k+suffix
                            assert int(v[field+"old"])==int(old[field]) and 0<=int(v[field])<=int(old[field])
                            actual=int(v[field+"new"])+int(v[field])
                            diff=actual-int(old[field])
                            cost[suffix]+=diff
                            cost[k]+=mul*diff
                            cost["U"]+=mul*diff
                summary.append([rule,mode,int(warm),eligible,slack,*[round(cost[k]/3,3) for k in ("1","2","L","F","D","U")]])
                if warm=="1": print(*summary[-1])
    save(out/"summary.tsv","rule mode warm eligible slack D1 DL L F D extra".split(),summary)

if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
