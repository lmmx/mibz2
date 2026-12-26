"""Replace the first full-merge hypotheses with P53–55 costs, before a paid body."""
from pathlib import Path
import json,sys
import prices as p
import round7_prices as x


def update(key,mode,prev):
    events=x.values("P53/summary",rule=key)
    geometry=x.values("P54/geometry",rule=key)
    ctrl=x.values("P54/summary",rule=key,order="G_first")
    mem=sum(t*x.mean("P55/summary","extra",rule=key,mode=mode,warm=w)
            for w,t in ((1,.6),(0,.4)))
    extra=key=="X71"
    # G first and separate common decisions on the corresponding paths.
    # Ignore any improvement to the unchanged positive decisions.
    c={k:v/x.unit for k,v in prev["removed_ns"].items()}
    c["differential G issue"]=x.G*(x.g_slot-x.i_slot)
    g,i,a,h,t,j=[events[k] for k in ("G","I","C","claims","G0","joined")]
    trial=geometry["trials"]
    assert events["nodes"]==g+i+a+x.S
    u=x.u
    drift={"inner2":(10,7),"inner3":(7,5),"inner4":(8,4),"tail":(7,5),
           "ordinal":(4,10),"raw":(0,0)}
    write,read=drift[mode]
    # Every extra comparison has both the compare and conditional jump,
    # including known cases for the guard and tail. Advance directly at
    # each leaf. No second decision after returning from a helper.
    d={**x.fixed,
       "decisions":x.miss*(.7*ctrl["total_split"]+.3*ctrl["total_split_h"]),
       "decision issue":2*ctrl["total_split_n"]*u,
       "G witness":t*(write+read)*u,"I coordinates":x.I*3*u,
       "cursor progress":(trial*3+t*2)*u,"contact arithmetic":(5*h+4*(geometry["left"]+geometry["right"]))*u,
       "new A insertions":g*(13+4*extra)*u,
       "negative I":i*4*u,"negative C":a*7*u,"extensions":j*7*u,
       "state":7*x.S*u,"serial dependence":trial*.43,
       "bounds":(a+g+i)*3*u*extra,
       "guide data":max(0,mem)}
    if mem<0: c["guide data"]=-mem
    if mode=="raw":
        # The G decision migrates to F, preserving its original miss
        # charge. No L credit for its comparison. Each adjacent load
        # and the second cursor are real.
        d["scan issued"]=x.S*12*u
        d["pressure at F"]=x.I*3*u
    if mode=="ordinal":
        d["chained raw load"]=t*.62
    if mode=="tail":
        d["disjoint test"]=x.L*45
    return c,d


def main(out):
    initial=json.loads((p.HERE/"results/prices7/ledger.json").read_text())
    assert p.base==initial["round7"]["reference"]
    data=initial["items"]
    p.items.update(data)
    variants=[]
    for key in ("X71","X72"):
        old=p.items.pop(key)
        for mode in ("inner2","inner3","inner4","ordinal","tail","raw"):
            c,d=update(key,mode,old)
            x.price(key,old["proposal"],c,d,old["constraint"])
            cur=p.items.pop(key)
            variants.append([key,mode,*[round(cur[k],6) for k in
                             ("ceiling_ms","gain_ms","adverse_ms","favourable_ms")]])
            if mode=="inner3":
                fixed=cur
        p.items[key]=fixed
    assert len(p.items)==41
    p.render(out)
    f=out/"ledger.json"
    ledger=json.loads(f.read_text())
    ledger["round7"]=initial["round7"]
    f.write_text(json.dumps(ledger,indent=2)+"\n")
    f=out/"prices.md"
    f.write_text(f.read_text().replace("# Prices on the direct route",
                 "# Round 7 · with full merge costs").replace("125.757 ms",f"{p.base:.3f} ms (projected F03)"))
    with (out/"placement.tsv").open("w") as f:
        print("key","mode","ceiling_ms","gain_ms","adverse_ms","favourable_ms",sep="\t",file=f)
        for r in variants:
            print(*r,sep="\t",file=f)

if __name__=="__main__":
    main(Path(sys.argv[1]))
