"""P16. Bound the duplicate copy and interior scan independently from W1 arcs."""
from collections import Counter
from pathlib import Path
import sys
from p11 import Block,Reader
from p13 import table,by_block
from p14 import read,units,tbl,asm,LABEL,EVENTS
from profile import save,sha

# Scanner loop head, first active test, final window, return.
SCAN={
    "D":(0x87d60,0x87d67,0x87de9,0x87dec,0x87e63),
    "J":(0x8af50,0x8af57,0x8afd9,0x8afe3,0x8b05a),
}
# Calls, then the common metadata block and the escape check.
SEAL={
    "D":(0x7c360,0x7c5bc,0x7c5f3,0x7c016,0x7c02d,0x7bfd5,0x7bfe7),
    "J":(0x7ed30,0x7ef8e,0x7efc5,0x7e9c7,0x7e9de,0x7e985,0x7e997),
}


def sizes(work):
    path=work/"p11.trace"
    assert sha(path.read_bytes())==table("P11/inputs")[0]["trace_sha256"]
    rows=[]
    total=Counter()
    lengths=Counter()
    with path.open("rb") as f:
        src=Reader(f)
        for i,r in by_block("P3").items():
            b=Block(src,r)
            c=Counter()
            for n,_ in b.words[256:]:
                if n<=16:
                    continue
                lengths[n]+=1
                c["long"]+=1
                c["bytes"]+=n
                c["small"]+=n<20
                c["once"]+=n==17
                for stride in (8,13,16,32,64):
                    c["w"+str(stride)]+=(n-4+stride-1)//stride
                # A separate tail can reuse an 8-byte pair.
                c["pairs"]+=(n-4)//16
                c["tail"]+=(n-4)%16>0
                c["tail8"]+=(n-4)%16>8
            rows.append((i,c))
            total.update(c)
        assert not f.read(1)
    assert total["bytes"]==4932671-1582874 and total["long"]==50976-20285
    print("geometry",total)
    return rows+[("total",total)],lengths


def observe(work,d,g):
    stem="w1-sim-"+d
    path=work/(stem+"-wiki-217.cg")
    assert sha(path.read_bytes())==next(r["simulation_sha256"] for r in tbl("inputs")
                                        if r["layout"]==d)
    base=next(r for r in tbl("parts") if r["layout"]==d and r["stage"]=="seal")
    base=Counter({k:int(base[k]) for k in EVENTS})
    child,call,names=read(path,LABEL["reduce"])
    a,b,c,l,r,t,z=SEAL[d]
    assert [child[k]["Ir"] for k in (a,b,c)]==[50976,20778,g["long"]]
    scan="::scan_long_word_flags"
    assert names[c].endswith(scan)
    code=asm(work/(stem+".asm"),LABEL["reduce"])
    assert code[a][0]==code[b][0]=="call"
    assert code[l][0]=="test" and code[t][0]=="mov"
    parts={"copy":call[a],"equality":call[b],"raw":Counter(),"unpack":Counter()}
    for pc,v in child.items():
        if l<=pc<r or t<=pc<z:
            assert v["Ir"]==398488
            parts["raw" if l<=pc<r else "unpack"].update(v)
    assert parts["raw"]["Ir"]==6*398488
    assert parts["unpack"]["Ir"]==5*398488
    q,r,s,t,u=SCAN[d]
    costs,more,_=read(path,scan)
    assert not more
    for name in ("entry","body","last","return"):
        parts[name]=Counter()
    for pc,v in costs.items():
        name="entry" if pc<q else "body" if pc<s else "last" if pc<u else "return"
        parts[name].update(v)
    total=sum((parts[k] for k in ("entry","body","last","return")),Counter())
    assert total==call[c]
    actual=costs[r]["Ir"]+costs[t]["Ir"]
    assert actual<=g["w13"]
    parts["other"]=base.copy()
    for k,v in parts.items():
        if k!="other":
            parts["other"].subtract(v)
    assert min(parts["other"].values())>=0
    assert sum(parts.values(),Counter())==base
    print(d,"scan, copy, equality shares",*[round(units(v)/units(base),6)
                                           for v in (total,call[a],call[b])])
    print("windows",actual,"early",g["w13"]-actual)
    print("scan",total["Ir"],units(total))
    rows=[[d,k,*[v[e] for e in EVENTS],f"{units(v):.2f}",f"{units(v)/units(base):.8f}"]
          for k,v in parts.items()]
    return rows,[d,costs[r]["Ir"],costs[t]["Ir"],actual,g["w13"],units(total)]


def main(work,out):
    rows,lengths=sizes(work)
    keys=sorted(rows[-1][1])
    costs=[]
    counts=[]
    for d in "DJ":
        a,b=observe(work,d,rows[-1][1])
        costs+=a
        counts.append(b)
    out.mkdir(exist_ok=True,parents=True)
    save(out/"lengths.tsv",["bytes","words"],sorted(lengths.items()))
    save(out/"sizes.tsv",["block"]+keys,[[i]+[v[k] for k in keys] for i,v in rows])
    save(out/"events.tsv",["layout","part",*EVENTS,"U","share"],costs)
    save(out/"summary.tsv","layout main tail total bound U".split(),counts)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
