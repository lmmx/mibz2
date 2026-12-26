"""P60. Feed checked P58 schedules into the P55 nominal memory ledger."""
from collections import Counter,defaultdict
from pathlib import Path
import csv,struct,subprocess,sys,tempfile
import p5,p13,p18,p39,p53,p55
from inventory import blocks
from profile import save,sha

ROOT=Path(__file__).resolve().parent
def advance(ops,raw,g,i):
    ns=len(raw)
    reads=[v for v in ops if v[0]==0]
    assert len(reads)==len(g)
    moved=[reads[0]]
    geom=iter(p53.events(g,i,ns,"aligned"))
    at=0
    for op in ops:
        code=op[0]
        if code==0: continue
        moved.append(op)
        if code not in (1,2,3,4): continue
        kind,l,h,q,j=next(geom)
        assert " GICC"[code]==kind and q==at
        if kind!="I" and h==g[q].end:
            at+=1
            moved.append(reads[at] if at<len(g) else (7,at,ns,0,0))
    assert at==len(g) and next(geom,None) is None
    assert [v for v in moved if v[0]!=7 and v[0]!=0]==[v for v in ops if v[0]!=0]
    return moved

def record(w,p):
    with p.open("xb") as f:
        for r,thin,_,v,sw in blocks(w/"stock.trace",217):
            raw,_=p5.endpoints(r,thin,v,sw)
            g,i=[p18.gaps(raw,t,r["n"],r["m"]) for t in range(2)]
            base,last=p55.order(raw,g,i,"X72")
            for ops in (base,advance(base,raw,g,i)):
                f.write(struct.pack("<3I",len(ops),last,len(g)))
                f.write(b"".join(struct.pack("<5I",*a) for a in ops))

def main(w,out):
    with tempfile.TemporaryDirectory() as td:
        t=Path(td)
        p39.records(w,t/"in")
        record(w,t/"events")
        prefix=(ROOT/"p39_cache.rs").read_text().split('    println!("mode')[0]
        prefix=prefix.replace("fn main() {","fn original() -> Vec<Block> {")+"    data\n}\n"
        code=(ROOT/"p26_cache.rs").read_text().split("fn model(")[0]+prefix
        code+=(ROOT/"p55_cache.rs").read_text().split("fn main()")[0]
        code+=(ROOT/"p60_cache.rs").read_text()
        (t/"audit.rs").write_text(code)
        print(sha(code.encode()),sha((t/"events").read_bytes()))
        subprocess.run(["rustc","-Dwarnings","--edition","2021","-O",str(t/"audit.rs"),"-o",str(t/"audit")],check=True)
        raw=subprocess.check_output([str(t/"audit"),str(t/"in"),str(t/"events")],text=True)
    control={(v["align"],v["warm"]):v for v in p13.table("P55/cache") if v["rule"]=="X72" and v["mode"]=="inner3"}
    counts=defaultdict(Counter)
    rows=list(csv.DictReader(raw.splitlines(),delimiter="\t"))
    for v in rows:
        mode,warm=v["mode"],int(v["warm"])
        ref=control[v["align"],v["warm"]]
        total=counts[mode,warm]
        total["n"]+=1
        for k in ("L","F","D"):
            for suffix,mul in (("1",1),("2",4)):
                field=k+suffix
                if mode in ("base","control"):
                    assert int(v[field])==int(ref[field+("old" if mode=="control" else "new")])
                diff=int(v[field])-int(ref[field+"new"])
                total[suffix]+=diff
                total[k]+=mul*diff
                total["U"]+=mul*diff
    summary=[]
    for (mode,warm),c in counts.items():
        assert c["n"]==3
        summary.append([mode,warm,*[round(c[k]/3,3) for k in ("1","2","L","F","D","U")]])
        if warm: print(*summary[-1])
    out.mkdir(parents=True)
    (out/"cache.tsv").write_text(raw)
    save(out/"summary.tsv","mode warm D1 DL L F D U".split(),summary)

if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
