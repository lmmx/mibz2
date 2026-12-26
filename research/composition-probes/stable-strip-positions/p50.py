"""P50. Artificial addresses and fresh reservation tests only."""
from collections import Counter,defaultdict
from pathlib import Path
import csv,struct,subprocess,sys,tempfile

import p5,p13,p39
from inventory import blocks
from profile import save,sha

ROOT=Path(__file__).resolve().parent


def points(w,file):
    cols=[]
    with file.open("wb") as f:
        for r,thin,_,volume,sw in blocks(w/"stock.trace",217):
            raw,_=p5.endpoints(r,thin,volume,sw)
            n,m,s=r["n"],r["m"],len(raw)
            fresh=max(17*s+12,m)
            available=fresh-17*s-12
            cols.append([r["block"],s,m,fresh,available,int(available>=2*s),
                         int(available>=4096),int(available>=8192)])
            f.write(struct.pack("<2I",n,s))
            for x,y,z,c in raw:
                f.write(struct.pack("<3I",x,y,z))
    return cols


def main(w,out):
    with tempfile.TemporaryDirectory() as tmp:
        t=Path(tmp)
        p39.records(w,t/"in")
        avail=points(w,t/"extra")
        rs=t/"p50.rs"
        rs.write_text((ROOT/"p26_cache.rs").read_text().split("fn model(")[0]+
                      (ROOT/"p50_cache.rs").read_text())
        print(sha((t/"extra").read_bytes()),sha(rs.read_bytes()))
        subprocess.run(["rustc","--edition","2021","-Dwarnings","-O",str(rs),"-o",str(t/"cost")],check=True)
        result=subprocess.check_output([str(t/"cost"),str(t/"in"),str(t/"extra")],text=True)
    costs=defaultdict(Counter)
    hits={}
    old={(v["align"],v["warm"]):v for v in p13.table("P39/cache") if v["mode"]=="direct4"}
    for v in csv.DictReader(result.splitlines(),delimiter="\t"):
        mode,eager,warm=v["mode"],int(v["eager"]),int(v["warm"])
        tag=(mode,eager,warm)
        fields="eligible queries stale lost over beyond groups matches joined G".split()
        case=[int(v[k]) for k in fields]
        assert hits.setdefault(mode,case)==case
        c=costs[tag]
        for k in ("L","F","D"):
            a,b=int(v[k+"1"]),int(v[k+"2"])
            if mode=="base":
                r=old[v["align"],v["warm"]]
                assert (a,b)==(int(r[k+"1"]),int(r[k+"2"]))
            c["d1"]+=a
            c["dl"]+=b
            c[k]+=a+4*b
            c["U"]+=a+4*b
    ref=[r for r in p13.table("F03/parts") if r["stage"]=="nodes"]
    check=[]
    for level in ("d1","dl"):
        actual=sum(int(r[level.upper()+"mr"])+int(r[level.upper()+"mw"]) for r in ref)/2
        for w0 in (0,1):
            model=costs["base",0,w0][level]/3
            check.append([level,w0,round(model,3),actual,round(100*(model/actual-1),4)])
            print(*check[-1])
    rows=[]
    for (mode,eager,w0),c in costs.items():
        old=costs["base",0,w0]
        rows.append([mode,eager,w0,*[round(c[k]/3,3) for k in ("d1","dl","L","F","D","U")],round((c["U"]-old["U"])/3,3)])
        if w0==1 and eager==0:
            print(mode,hits[mode],rows[-1][-1])
    out.mkdir(parents=True)
    (out/"cache.tsv").write_text(result)
    save(out/"room.tsv","block strips m fresh spare two_words fold2048 fold4096".split(),avail)
    save(out/"coverage.tsv",["mode",*fields],[[k,*v] for k,v in hits.items()])
    save(out/"check.tsv","level warm model measured error_pct".split(),check)
    save(out/"summary.tsv","mode eager warm d1 dl L F D U extra".split(),rows)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
