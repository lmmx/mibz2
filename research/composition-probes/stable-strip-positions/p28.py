"""P28 producer, guard, peak initialization and branch accounting."""
from collections import Counter
from pathlib import Path
import csv
import subprocess
import tempfile
import sys

import p13,p27
from profile import save

ROOT=Path(__file__).resolve().parent
WIDTHS=(16,20,24,28,32,40,48,64)


def cache(positions,where,counts):
    with tempfile.TemporaryDirectory() as tmp:
        tmp=Path(tmp)
        file=tmp/"cost.rs"
        counts_file=tmp/"bounds"
        counts_file.write_text("".join(str(r["nodes"])+"\n" for r in counts.values()))
        file.write_text((ROOT/"p26_cache.rs").read_text().split("fn model(")[0]+
                        (ROOT/"p28_cache.rs").read_text())
        subprocess.run(["rustc","--edition","2021","-O",str(file),"-o",str(tmp/"cost")],check=True)
        with (where/"cache.tsv").open("w") as f:
            subprocess.run([str(tmp/"cost"),str(positions),str(counts_file)],stdout=f,check=True)
    with (where/"cache.tsv").open() as f:
        rows=list(csv.DictReader(f,delimiter="\t"))
    for r in rows:
        if r["phase"]=="bottom" and r["mode"]=="eight" and int(r["t"]) in [1,16]:
            v,=[x for x in p13.table("P26/cold") if x["order"]=="bottom" and
                x["align"]==r["offset"] and x["pad"]==r["t"] and x["index"]=="sparse"]
            assert all(v[level+field]==r[name+str(i)] for level,name in [("D1","cold"),("DL","last")]
                       for i,field in enumerate("qdr"))
    return rows


def mean(rows,phase,mode,t=1):
    x=[int(r["charged"]) for r in rows if r["phase"]==phase and r["mode"]==mode and int(r["t"])==t]
    assert len(x)==3
    return sum(x)/3


def peaks(old,blocks,count,scheme,t):
    cap=[0]*count
    init=[0]*count
    covered=use=0
    for j,(i,b) in enumerate(old.items()):
        k=j%count
        est=blocks[i]
        m=b["edges"]
        need=b["normal"]
        top=max(need,m+t-1)
        assert b["strips"]>=205 and 5*b["strips"]<=m
        if scheme in ("guard","forced"):
            top=max(top, m+t-1+4*max(3*b["strips"]+3,est["nodes"]+1+est["extra_bound"]))
        target=top if scheme in ("forced","spare") else need
        if cap[k]<target: cap[k]=max(4,target,2*cap[k])
        if scheme=="base" and count==1:
            assert cap[k]==b["edge_cap"]
        if scheme!="base" and cap[k]>=top:
            target=top
            covered+=1
            use+=est["records"]
        init[k]=max(init[k],target)
        assert init[k]<=cap[k]
    return [count,scheme,t,covered,use,sum(init),sum(cap),max(cap)]


def broader(rows,blocks,counts):
    p=p13.table("P27/base")[0]
    full=sum(float(p[k]) for k in ("wire","bottom","append"))
    widths=[]
    for b in blocks:
        b.sort(key=lambda r:r[3])
        widths.extend(r[2] for r in b)
    out=[]
    for t in WIDTHS:
        suffix=Counter()
        for b,c in zip(blocks,counts.values(),strict=True):
            end=1024*c["chunks"]
            high=0
            for _,p,n,dst,band in b:
                w=(n+t-1)//t*t
                assert p%1024+n<=1008
                cross=p+w-end
                suffix["beyond_tail"]+=int(cross>0)
                suffix["beyond_chunk"]+=int(p%1024+w>1024)
                suffix["end"]+=int(dst+w>c["rows"])
                high=max(high,cross)
            suffix["blocks"]+=int(high>0)
            suffix["maximum"]=max(suffix["maximum"],high)
            assert high<=max(0,t-17)
        its,vectors,extra,ops,h,l,r,lo,history=p27.model(widths,t,"repeat")
        assert h==r==0 and l==its
        issue=(vectors*4+ops+2*len(widths))*.25
        branch=14*max(lo,history)
        mem=mean(rows,"bottom","eight",t)
        rem=full-issue-branch-mem
        out.append([t,its,vectors,extra,*[suffix[k] for k in ("blocks","beyond_tail","maximum",
                    "beyond_chunk","end")],lo,history,f"{issue:.2f}",branch,f"{mem:.2f}",
                    f"{rem:.2f}",f"{rem+vectors*.25:.2f}"])
    return out


def main(positions,where):
    old=p13.by_block("P13/counts")
    counts=p13.by_block("P24/counts")
    assert list(old)==list(counts)
    blocks=list(p27.rows(positions))
    where.mkdir(exist_ok=False,parents=True)
    table=cache(positions,where,counts)
    inventory=[]
    for ix,r in old.items():
        c=counts[ix]
        most=3*r["strips"]+3
        left=most-c["nodes"]-1
        assert left>=0 and c["extensions"]<=c["extra_bound"]
        inventory.append([ix,most,left,c["extensions"],c["extra_bound"],int(left>=c["extensions"]),
                          int(left>=c["extra_bound"]),max(0,c["extra_bound"]-left)])
    print("fit",sum(r[5] for r in inventory),sum(r[6] for r in inventory))
    save(where/"bounds.tsv","block most spare actual maximum actual_fit all_fit add_slots".split(),inventory)
    sims=[peaks(old,counts,n,scheme,t) for n in (1,10) for t in (16,32,64)
          for scheme in ("base","spare","guard","forced")]
    save(where/"peaks.tsv","workers scheme step blocks records init cap largest".split(),sims)
    summary=[]
    for mode in ("old","dense","eight","twelve","moved"):
        vals=[mean(table,phase,mode) for phase in ("cold","warm")]
        if mode!="old":
            vals.extend(mean(table,"bottom",mode,t) for t in (1,16))
        else: vals.extend((0,0))
        summary.append([mode,*[f"{v:.2f}" for v in vals]])
    save(where/"summary.tsv","storage cold warm read read16".split(),summary)
    print(summary)
    wide=broader(table,blocks,counts)
    save(where/"wide.tsv",("t iterations vectors excess beyond_blocks beyond_rows longest beyond_chunk "
         "end private history issue branch memory room zip_room").split(),wide)
    print("room",[(r[0],r[-2]) for r in wide])


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
