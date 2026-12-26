"""P39. Nominal node and raw-coordinate access patterns, no program execution."""
from bisect import bisect_left
from collections import Counter, defaultdict
import csv
from itertools import accumulate
from pathlib import Path
import struct,subprocess,sys,tempfile

import inventory,p13,p30,p31
from profile import save,sha

ROOT=Path(__file__).resolve().parent


def records(work,file):
    totals=Counter()
    with file.open("wb") as f:
        for row,thin,thick,rows,strips in inventory.blocks(work/"stock.trace",217):
            g=p30.Map(rows,strips)
            base=list(accumulate(thin,initial=0))
            write=list(accumulate(thick,initial=0))
            lo=last=0
            records=[]
            image=[None]*len(strips)
            for i,(x,t,w,c) in enumerate(strips):
                rank=base[c]+t
                last+=1+(x>lo)
                lo=x+w
                k=write[c]
                write[c]+=1
                assert last<65536 and i<65536 and max(g.n,g.m,x,g.y[i],rank)<1<<20
                assert image[k] is None
                image[k]=(g.y[i],rank,w)
                tag=c+(bisect_left(g.f[:256],lo)<<8)
                records.append((last,i,rank,k,tag))
            last+=lo<g.n
            mass=0
            for (y,r,w),(next_y,next_r,_) in zip(image,image[1:]+[(g.n,g.m,0)]):
                assert next_y-next_r-(y-r)==w
                assert r+mass==y
                mass+=w
            ranges=defaultdict(list)
            for a,b,y,c,i in p31.clipped(g,Counter()):
                ranges[c].append(records[i][3])
            totals.update(blocks=1,active=len(ranges),strips=len(records))
            f.write(struct.pack("<5I",len(records),g.m,row["nodes"],last,len(ranges)))
            for rec in records:
                f.write(struct.pack("<5I",*rec))
            for c,idx in ranges.items():
                assert idx==list(range(idx[0],idx[-1]+1))
                f.write(struct.pack("<3I",idx[0],idx[-1]+1,c))
                totals["diagonal"]+=len(idx)
    assert totals==Counter(blocks=117,active=2742,strips=375526,diagonal=13272)
    print(totals,sha(file.read_bytes()))


def run(work,out):
    with tempfile.TemporaryDirectory() as tmp:
        temp=Path(tmp)
        head=(ROOT/"p26_cache.rs").read_text().split("fn model(")[0]
        rs=temp/"p39.rs"
        rs.write_text(head+(ROOT/"p39_cache.rs").read_text())
        records(work,temp/"in")
        subprocess.run(["rustc","-Dwarnings","--edition","2021","-O",str(rs),"-o",str(temp/"cost")],check=True)
        result=subprocess.check_output([str(temp/"cost"),str(temp/"in")],text=True)
    out.mkdir(exist_ok=False,parents=True)
    (out/"cache.tsv").write_text(result)
    tally=defaultdict(Counter)
    for r in csv.DictReader(result.splitlines(),delimiter="\t"):
        mode,w=r.pop("mode"),int(r.pop("warm"))
        c=tally[mode,w]
        for part in ("L","F","D"):
            a,b=[int(r[part+str(i)]) for i in (1,2)]
            c["d1"]+=a
            c["dl"]+=b
            c[part]+=a+4*b
            c["U"]+=a+4*b
    measured=[a for a in p13.table("P22/machine") if a["part"]=="nodes"]
    rows=[]
    for label in ("D1","DL"):
        mean=sum(int(r[label+"mr"])+int(r[label+"mw"]) for r in measured)/2
        actual=tally["old",1][label.lower()]/3
        rows.append([label,mean,round(actual,2),round((actual/mean-1)*100,4)])
        print(*rows[-1])
    save(out/"check.tsv","level measured model error_percent".split(),rows)
    rows=[]
    for (mode,w),c in tally.items():
        compare=tally["old",1]
        rows.append([mode,w,*[round(c[k]/3,2) for k in ("d1","dl","L","F","D","U")],
                     round((c["U"]-compare["U"])/3,2)])
        print(*rows[-1])
    save(out/"means.tsv","mode warm first last L F gather U extra".split(),rows)


if __name__=="__main__":
    run(*map(Path,sys.argv[1:]))
