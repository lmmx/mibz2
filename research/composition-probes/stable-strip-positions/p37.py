"""P37. Bound credits and price projection of already-known D overlaps in U."""
from collections import Counter,defaultdict
from pathlib import Path
import sys

import p13,p14,p32
from p23 import one
from profile import save,sha,LABEL
from score import EVENTS


# All ranges are half-open on the SHA checked Q3 binaries.
CUT={
 "D":(0x7c17e,0x7c330,0x7c6f3,0x7c863,0x7c8fc,
      0xac45b,0xacc48,0xacf10,
      ((0xac901,0xac955),(0xaca73,0xacb94),(0xace70,0xacef4))),
 "J":(0x7eb34,0x7ecf0,0x7f0c5,0x7f235,0x7f2d7,
      0xb06f7,0xb0f39,0xb1230,
      ((0xb0bc2,0xb0c16),(0xb0d48,0xb0e74),(0xb1190,0xb1214))),
}


def observe(work,l):
    f=work/("q3-sim-"+l+"-wiki-217.cg")
    assert sha(f.read_bytes())==p32.lookup("Q3/inputs",l)[0]["simulation_sha256"]
    parts=defaultdict(Counter)
    base={r["stage"]:Counter({k:int(r[k]) for k in EVENTS}) for r in p32.lookup("Q3/parts",l)}
    x,y,call,a,b,z,i,u,skip=CUT[l]
    r,c,n=p14.read(f,LABEL["reduce"])
    assert r[x]["Ir"]==124220 and r[a]["Ir"]==50976
    start,_,end,*_=p32.CUT[l]
    for pc,d in r.items():
        if start<=pc<end:
            parts["inline_check"].update(d)
        elif x<=pc<start:
            parts["inline_suffix"].update(d)
        elif end<=pc<y:
            parts["inline_append"].update(d)
        elif a<=pc<b:
            parts["long_flags"].update(d)
    assert r[call]["Ir"]==30691 and n[call].endswith("::scan_long_word_flags")
    parts["long_scan"].update(r[call])
    parts["long_scan"].update(c[call])
    # The hit test and append branches and all nested allocations below
    # the hit loop remain charged. The entire external search call is
    # credited, with the cost of its replacement included separately.
    v,c,n=p14.read(f,p14.EDIT)
    assert sum(v.values(),Counter())+sum(c.values(),Counter())==base["edit"]
    assert v[z]["Ir"]==v[i]["Ir"]==v[u]["Ir"]==117
    for pc,d in v.items():
        if not z<=pc<u:
            continue
        if any(left<=pc<right for left,right in skip):
            key="hit"
        elif pc<i:
            key="edit_suffix"
        else:
            key="edit_interior"
        parts[key].update(d)
        if pc in c:
            assert key=="hit" or "dictionary" in n[pc] or "emit_band_range_hits" in n[pc]
            parts[key].update(c[pc])
    for stage,groups in (("seal",("inline_check","inline_suffix","inline_append","long_flags","long_scan")),
                         ("edit",("edit_suffix","edit_interior","hit"))):
        rest=base[stage].copy()
        for key in groups:
            rest.subtract(parts[key])
        assert min(rest.values())>=0
        parts["other_"+stage]=rest
    assert p14.units(parts["inline_check"])==sum(one("P32/budget","U",layout=l,part=k)
                                                  for k in ("inline","length"))
    return parts


def overhead(limit,kind,cache):
    # Forecast model. Charge failures at equal effort to the cap.
    total=Counter()
    probe=p13.by_block("P36/costs")
    good=0
    for _,v in probe.items():
        total["search"]+=min(v["queries"],limit)
        total["split"]+=v["split"]
        if v["queries"]<=limit:
            total.update(v)
            total["split"]-=v["split"]
            good+=1
    b={r["site"]:{k:int(v) for k,v in r.items() if k!="site"} for r in p13.table("P34/branches")}
    def estimate(site):
        return (b[site]["scalar"]+b[site]["history"])/2
    Q=total["search"]
    c=total["last_miss"]
    pos=total["positions"]
    terms={}
    u=.25
    miss=14
    if kind=="select":
        tests=50480*Q/3902
        terms["probe"]=tests*(10*u+cache)+miss*estimate("strip_select_loop")*Q/3902
    else:
        tests=46001*Q/3902
        terms["probe"]=tests*(8*u+cache)+miss*(estimate("strip_loop")+estimate("strip_lt"))*Q/3902
    terms["projection"]=Q*(42*u+2*cache+miss*.09)+total["split"]*(17*u+miss)
    terms["staging"]=total["ranges"]*(28*u+miss)+pos*(11*u+cache*.6)
    # Greedy skip only upon non-disjoint terminal spans, anticipated
    # before the final hit array is sorted, no cost credited for that sort.
    terms["overlap"]=total["interior"]*9*u+total["ranges"]*11*u+total["repeated"]*(65*u+miss)
    terms["lookup"]=c*((10*u+cache)*13+miss*1.8)+pos*(16*u+.2*cache)
    terms["convert"]=pos*10*u+total["same"]*(33*u+cache*2+miss*.15)+total["suffix"]*12*u
    terms["guard"]=117*88
    return [limit,kind,cache,good,Q,pos,c,*[round(x,2) for x in terms.values()],round(sum(terms.values()),2)]


def main(work,out):
    events=[]
    allowances=[]
    for l in "DJ":
        p=observe(work,l)
        for k,d in p.items():
            events.append([l,k,*[d[v] for v in EVENTS],p14.units(d)])
        full=sum(p14.units(d) for k,d in p.items() if k!="hit" and not k.startswith("other"))
        old=one("P32/allowances","gross",layout=l,mode="all")
        gate=one("P32/allowances","gate",layout=l,mode="all")
        drift=one("P32/allowances","drift",layout=l,mode="all")
        price=overhead(1024,"select",.8)[-1]
        allowances.append([l,old,full,full-old,price,gate,drift,round(full-price-gate,2),
                           round(full-price-gate-drift,2)])
        print(*allowances[-1])
    models=[overhead(n,k,c) for n in (64,1024) for k in ("select","branch") for c in (.3,.8,2,5)]
    for row in models:
        if row[2]==.8:
            print(*row)
    out.mkdir(exist_ok=False,parents=True)
    save(out/"events.tsv",["layout","part",*EVENTS,"U"],events)
    save(out/"credit.tsv","layout scan combined extra solve gate drift left after_drift".split(),allowances)
    save(out/"charges.tsv","limit method cost blocks queries positions lookups probe projection staging overlap lookup convert guard total".split(),models)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
