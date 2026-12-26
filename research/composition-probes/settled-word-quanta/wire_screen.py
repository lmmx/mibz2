"""F10. Charge actual lowerings and the separately audited producer."""
import argparse
from collections import Counter
import json
from pathlib import Path
import numpy as np

from admission import total
from geometry import traces
from lab import FLAGS, HERE, HOME
from ordinals import Plan, crc_price, dispatch, section, sources
from prices import ANCHOR, Ledger, X1, wall
from runs import split_runs
from wire import ARMS
from wire_checks import SAVE, inspect_rows


def continuations(split, admission, layout):
    hist=Counter()
    clips=Counter()
    for t,x in zip(traces(split,layout),admission,strict=True):
        assert x["open"]==t.row["open"]
        if not x["strict4"]:
            continue
        v=t.lengths
        first,last,shorts,ex=split_runs(t,v>16)
        ends=np.r_[0,t.ends]
        after=t.sizes.cumsum()
        earlier=after[np.searchsorted(after,first[ex],side="right")]
        full=first[ex]+shorts[ex]//8*8
        ok=(full+8<=earlier)&(ends[-1]>=65664)&(ends[-1]-ends[first[ex]]>=4096+128)
        pos=last[ex][ok]-1
        pos=pos[v[pos]>128]
        assert len(pos)==x["h128k8_selected"]
        lens=v[pos]
        hit=ends[-1]-ends[pos] >= (lens+63)//64*64
        for entries,kind in ((lens[hit],hist),(lens[~hit],clips)):
            key,counts=np.unique(entries,return_counts=True)
            kind.update({int(i):int(c) for i,c in zip(key,counts)})
    return hist,clips


def advance_cost(paths,base,source,rate,hist,clips):
    # One and two additional groups have their own paths. From then on
    # the repeated loop adds a pair and uses at most one odd epilogue.
    amounts=[0]+[paths[f"more{i}"]["ops"] for i in range(1,5)]
    step=amounts[4]-amounts[2]
    assert step>=8
    issue=rate["issue"]
    # Charge the ticket issue to spelling. F3 already paid address and
    # bounds work in the CRC jump, do not spend that allowance again.
    fees=3+6+5+source+rate["ticket"]/issue
    over=0
    for n,count in hist.items():
        k=(n-128+63)//64
        v=amounts[k] if k<=4 else amounts[3+(k%2==0)]+((k-3)//2)*step
        control=base+7*(n//64-2)
        over+=count*max(0,v-control-fees)
    # Clipped calls are a terminal effect only. Pay an entire additional
    # small-writer call on top of the route at each such occurrence.
    for n,count in clips.items():
        over+=count*(max(0,paths["clip"]["ops"]-base-fees)+rate["long"]/issue)
    return over*issue


def price(arm,layout,report,items,code,prod,control,cont):
    assert code["binary"]==prod["binary"]
    q=total(items)
    x=total(items,"strict4")
    design=Plan(arm[0],scale=4)
    w=section(x,"h128k8_")
    b=Ledger(q["output"],layout)
    z=b.rates
    u=z["issue"]
    per=X1/q["output"]/1e6
    free,save,cost,_,_=crc_price(b,design,x)
    dispatch(design,z,q,x,w,(free,save,cost))
    cost["branch alignment"] = (0 if layout=="D" else 2)*w["groups"]*u
    sources(design,z,x,w,(free,save,cost))
    def estimate():
        return ANCHOR-wall(sum(save.values())*per,sum(cost.values())*per)
    initial=estimate()
    if report["split"]=="train":
        prior=json.loads((SAVE.parent/"f9/prices.json").read_text())[layout][design.key]
        assert abs(initial-prior["saved_ms"])<1e-9
    core=report["counts"]
    p=code["paths"]
    c=control["paths"]
    small=w["exits"]-w["selected"]
    regular=min(r["ops"] for r in code["crc"])
    jump=max(r["ops"] for r in code["crc"])
    assert all(r["shuffles"]==4 and r["swaps"]==0 for r in code["crc"])
    assert not any(p[k]["calls"] for k in p if k!="clip")
    assert regular>=27 and jump>40
    upper=max(c[k]["ops"] for k in ("to64","to127"))
    addr=4 if arm=="O4" else 3
    observed={"short path": max(0,p["short"]["ops"]-(68 if layout=="D" else 70))*w["groups"]*u,
              "small exits": max(0,p["small"]["ops"]-upper-9-addr)*small*u,
              "CRC group": max(0,regular-27)*core["full64"]*u,
              "CRC jump": max(0,jump-65)*core["jump64"]*u}
    hist,clips=cont
    assert sum(hist.values())+sum(clips.values())==w["selected"]
    assert sum((n-128+63)//64*count for n,count in hist.items())==core["continuation64"]
    observed["long exits"]=advance_cost(p,c["to191"]["ops"],addr+(3 if arm=="F4h" else 0),
                                        z,hist,clips)
    cost.update(observed)
    after_kernel=estimate()
    raw=q["dict_codes"]-q["edit_words"]
    short=core["ordinals"]-core["returned"]+core["returned_zero"]
    assert short+q["old_long"]+core.get("seal_overflow",0)==raw
    suffix=raw-short
    used=prod["short"]["ops"]*short+prod["suffix"]["ops"]*suffix
    grant=sum(cost[k] for k in ("ordinal and inverse","spare and packed","queue and additional hot bytes"))
    production={
        "extra insert":max(0,used*u-grant),
        "extra binding":max(0,prod["band"]["ops"]-6)*core["band_relabel"]*u,
        "literal copy":core["literal_mirror"]*z["copy"],
        "extra field":2*x["suffix"]*z["copy"] if arm=="F4h" else 0,
    }
    cost.update(production)
    end=estimate()
    return dict(arm=arm,layout=layout,split=report["split"],baseline=initial,kernel=after_kernel,
                corrected=end,stress=ANCHOR-wall(0.90*sum(save.values())*per,1.25*sum(cost.values())*per),
                debits={k:v*per for k,v in {**observed,**production}.items()},
                regular=regular,jump=jump,entries=raw,short=short,bands=core["band_relabel"],
                packed=core["ordinal_bytes"],continuations=sum(hist.values()),clipped=sum(clips.values()),
                read_saving=report["read_saving"],multiply_saving=report["poly_saving"],
                eligible=end>0 and report["read_saving"]>=0.20 and report["poly_saving"]>=0.20)


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--arm",nargs="+",choices=ARMS,default=list(ARMS))
    p.add_argument("--routes",type=Path,default=SAVE/"routes.json")
    p.add_argument("--producer",type=Path,default=SAVE/"producer.json")
    p.add_argument("--summary",action="store_true")
    args=p.parse_args()
    controls=json.loads((SAVE.parent/"f7/routes.json").read_text())
    routes=json.loads(args.routes.read_text())
    producer=json.loads(args.producer.read_text())
    res=[]
    for split in ("train","held"):
        runs=None
        for arm in args.arm:
            report,items=inspect_rows(arm,"aot","D",split)
            if runs is None:
                a,b=[continuations(split,items,layout) for layout in FLAGS]
                assert a==b
                runs=a
            for layout in FLAGS:
                row=price(arm,layout,report,items,routes[layout][arm],producer[layout][arm],
                          controls[layout]["control"],runs)
                if args.summary:
                    print(arm,layout,split,*(round(row[k],4) for k in
                          ("baseline","kernel","corrected","stress")),row["eligible"])
                res.append(row)
    if not args.summary:
        print(json.dumps(res,sort_keys=True,indent=1))


if __name__=="__main__":
    main()
