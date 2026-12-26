"""F7 paid screen. All estimates are model terms, never host timings."""
import argparse
import json
from collections import Counter

from group_work import ROOT, SETS, data, observe
from grouped import NAMES
from lab import FLAGS, HOME
from paper import joint
from prices import ANCHOR, X1, Ledger, wall
from views import Design, charges


def screen(arm, split, layout, routes, work):
    g=data(split)
    x=g["all"]
    folder = ROOT.parent if split=="train" else HOME
    summary=json.loads((folder/f"runs-{split}.json").read_text())
    n=Counter(work["counts"])
    cap={"actions":{"129..16384":dict(entries=n["seed_words"],entry_bytes=n["seed_bytes"],
                                        entry_tail=n["seed_tail"])}}
    b=Ledger(x["output"], layout)
    p=b.rates
    u=p["issue"]
    per=X1/x["output"]/1e6
    joint(b,"J129",129,"four","J129","",data=g,cap=cap)
    a=b.entries["J129"]
    credit=sum(a["removed"].values())
    fee=sum(a["added"].values())-a["added"]["short bound premium"]
    algo=Design(arm[0],arm[1],8)
    _,before,after,_=charges(algo,p,x,summary,n["band_relabel"])
    first=ANCHOR-wall(credit+sum(before.values())*per,fee+sum(after.values())*per)
    before["group edges"]=3*7*n["groups"]*u
    after["extra group control"]=(n["groups"]+3*sum(n[f"exit{k}"] for k in range(8))+5*n["pages"])*u
    after["destination"]=n["group_short"]*u
    after["exact short suffix"]=n["exact_short"]*13*u
    if arm=="AC8J":
        before["address shift"]=n["group_short"]*u
        q=summary["buckets"]["b9s8"]
        # Debit both layouts of the payload. The F6 mirror included the
        # fallback dictionary and all irreducible holes. Never claim credit
        # for initializing fewer holes. Allow ten cold capacity doublings.
        cold=10*8192*17
        actual=n["tag_zero"]+n["packed_zero"]+n["spare_zero"]
        after["extra initialization"]=max(actual-q["hole_bytes"],0)*p["zero"]
        after["physical packing"]=(n["ordinal_bytes"]+cold)*p["copy"]
        after["route count"]=n["emit"]*6*u
    after["terminal control"]=(n["exact_long"]*4+n["exact_calls"]*12+n["rebase"]*6)*u
    ctrl=routes[layout]["control"]
    body=routes[layout][arm]
    c=ctrl["paths"]
    m=body["paths"]
    extra=m["short"]["ops"]-(68 if arm=="AC8J" else 76)
    after["extra short instructions"]=max(0,extra)*n["groups"]*u
    interim=ANCHOR-wall(credit+sum(before.values())*per,fee+sum(after.values())*per)
    # Optimistic for both: charge only the shortest two regular loop
    # lengths. No debit for any jump or for a continuation or memcpy.
    small_longs=max(0,n["long_visits"]-n["exact_long"]-n["actions"])
    limit=max(c["to64"]["ops"],c["to127"]["ops"])+11
    regular=min(v["ops"] for v in body["crc"])
    old=min(v["ops"] for v in ctrl["crc"])
    assert regular>=old
    after["extra regular CRC"]=max(0,regular-old)*n["full64"]*u
    after["extra small LONG"]=max(0,m["to128"]["ops"]-limit)*small_longs*u
    paid=ANCHOR-wall(credit+sum(before.values())*per,fee+sum(after.values())*per)
    # Only the portion reached via the 4-YMM group operator can call
    # this continuation site. The legacy exact kernel has no such call.
    calls=m["more_copy"] is not None and m["more_inline"] is None
    assert n["terminal_long"]<=n["long_visits"]
    minimum=max(0,n["actions"]-n["exact_long"]-n["terminal_long"]) if calls else 0
    return dict(arm=arm,split=split,layout=layout,full_group_ops=m["short"]["ops"],
                regular_extra_ops=regular-old,long_extra_ops=max(0,m["to128"]["ops"]-limit),
                groups=n["groups"],exact_tail=n["exact_short"],estimate_ms=first,
                after_short_ms=interim,after_charges_ms=paid,continuation_calls_min=minimum,
                added={k:v*per for k,v in after.items()},removed={k:v*per for k,v in before.items()},
                eligible=(paid>0 and not calls and not m["short"]["calls"] and
                          work["output_read_drop"]>=0.20 and work["multiply_ratio"]<=0.80))


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--arm",nargs="+",choices=NAMES,default=list(NAMES))
    p.add_argument("--split",nargs="+",choices=SETS,default=list(SETS))
    p.add_argument("--routes",type=str,default=str(ROOT/"routes.json"))
    p.add_argument("--small",action="store_true")
    args=p.parse_args()
    r=json.load(open(args.routes))
    out=[]
    for arm in args.arm:
        for split in args.split:
            counts=observe(arm,"aot" if arm=="AC8J" else "portable","D",split)
            for layout in FLAGS:
                v=screen(arm,split,layout,r,counts)
                if args.small:
                    print(arm,split,layout,*(round(v[k],3) for k in
                          ("estimate_ms","after_short_ms","after_charges_ms")),
                          v["continuation_calls_min"],v["eligible"])
                out.append(v)
    if not args.small:
        print(json.dumps(out,indent=2,sort_keys=True))


if __name__=="__main__":
    main()
