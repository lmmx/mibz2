"""F12. Direct seal costs from F11a, with F10 unchanged-path lowerings."""
import csv
from dataclasses import dataclass
import io
import json

from admission import SHORT, total
from lab import HOME, digest
from ordinals import Plan, crc_price, dispatch, section, sources
from paper import ranking
from prices import Ledger, R, SHAPES, X1

SAVE=R/"f12"
PREV=json.loads((R/"f10/routes.json").read_text())
STOCK=json.loads((R/"f7/routes.json").read_text())
SEED={"Z":"stock CRC", "C":"stock word update",
      "W":"weighted word", "I":"interior scan with weighted word"}
TAPE={"O":"tape", "F":"head slab"}
GUARD={"U":"u16","N":"native","D":"dense"}
ROOM={"C":"clip","W":"whole","P":"page","K":"const"}


@dataclass(frozen=True)
class Direct:
    source: str
    seed: str
    gate: str = "U"
    length: str = "W"
    k: int = 8

    @property
    def key(self):
        return f"{self.source}{self.seed}{self.gate}{self.length}{self.k}"

    @property
    def name(self):
        return ", ".join([TAPE[self.source],SEED[self.seed],GUARD[self.gate],
                          ROOM[self.length],f"{self.k} codes"])


def proposals():
    for source in TAPE:
        for seed in SEED:
            for gate in GUARD:
                yield Direct(source,seed,gate)
        for seed in ("W","I"):
            for room in ("C","P","K"):
                yield Direct(source,seed,length=room)
            for group in (4,16):
                yield Direct(source,seed,k=group)


def rows():
    path=HOME/"reservation-train.tsv"
    assert digest(path)==json.loads((R/"f11/guards.json").read_text())["sha"]
    with path.open() as f:
        return [{k:int(v) for k,v in r.items()} for r in csv.DictReader(f,delimiter="\t")]


def build(d,z,q,t,x,w,book):
    """Replace the F10 remap rather than layering a third dictionary."""
    free,save,cost=book
    u,c,h,a,m=[z[k] for k in ("issue","clk","hot","zero","copy")]
    for term in ("ordinal and inverse","binding","spare and packed","cold and tag clear",
                 "queue and additional hot bytes","raw lookup for RLE","edit return"):
        del cost[term]
    # Every nonliteral short insertion advances its class, checks both
    # destinations and stores the tag and two payloads. Count additions
    # to the ordinary write. Charge repeated literal mirrors per attempt.
    n=t["blocks"]
    cost["short allocation"] = 19*u*t["sq_short_bands"]
    cost["literal aliases"] = (16+4+1)*256*n*m
    cost["extra raw stores"] = 16*t["sq_short_bands"]*(h+m)
    cost["seal mode"] = u*(2*q["bands"]+6*t["old_long"])
    cost["edit return"] = t["edit_words"]*(24*u+z["l1"]+16*m)
    cost["cold and tags"] = (20*(SHORT*20+16)+SHORT*n)*a
    cost["lookup for editing"] = 2*t["edit_words"]*z["l1"]
    cost["guard and maximum"] = t["dict_long"]*2*u
    if d.gate=="D":
        # Keep the real dense code through construction and chase. Lookup
        # its compact address and width on consumption. No sparse raw ID.
        del cost["cold and tags"]
        del cost["lookup for editing"]
        del cost["literal aliases"]
        cost["dense map"] = t["raw"]*(2*m+2*u)+20*SHORT*4*a
        cost["dependent map"] = (w["shorts"]+w["exits"])*(u+0.1*z["l1"])
    else:
        # Cold recovery by a traverse in first-assignment order.
        name=GUARD[d.gate]
        cost["late dense retry"]=(t[name+"_second"]+t[name+"_reseal"])*(
            t["bands"]*20*u+t["raw"]*(12*u+17*m))/max(1,n)
    if d.length=="P":
        cost["remaining codes"] = 3*w["views"]*u
    if d.length=="K":
        cost["clamp and rebase"] = 2*w["views"]*u
    if d.source=="F":
        cost["head length"] = 2*x["suffix"]*m


def seed(d,z,t,x,book):
    free,save,cost=book
    if d.seed in ("C","Z"):
        return 0
    stock=(x["h128_code_bytes"]-x["h128_tail"])//64*8+x["h128_codes"]
    for term in ("wide dictionary fold","scalar dictionary tails","word seed, inverse, store"):
        del cost[term]
    u,c,h,a=[z[k] for k in ("issue","clk","hot","zero")]
    fused=d.seed=="I"
    r=t if fused else x
    count=r["sq_words129"]+x["late129"]
    vec=r["sq_vec129"]+x["late_vec129"]
    parts=r["sq_part129"]+x["late_part129"]
    assert count>=x["h128_codes"]
    # Two carryless products per vector and one to compact the high
    # 32 polynomial bits of the total. Charge 13 instructions and one
    # power read per 16 bytes. Plus one partial shuffle and a final fold.
    cost["inverse products"] = vec*(13*u+16*h)
    cost["partial shuffle"] = parts*(10*u+16*h)
    cost["finish seeds"] = count*(36*u+4*c+8*h)
    cost["inverse tables"] = 10*(16384+256)*a
    if fused:
        # Credit only actual windows to first success. Read every raw
        # vector and do the remaining edges even after an early hit.
        windows=r["sq_windows129"]
        free["retired interior scan"] = 20*u*windows
        save["retired interior scan"] = 13*u*windows
        cost["rolling equality"] = (10*u+16*h)*r["sq_vec129"]
        cost["last edges and suffix"] = 28*u*r["sq_words129"]
        cost["seal seed mode"] = 2*u*r["old_long"]
    return 2*vec+count-stock


def extension(paths,base,source,rate,w,drop=0):
    n=w["selected"]-w["clip"]
    fees=3+6+5+source+rate["ticket"]/rate["issue"]
    v=[0]+[paths["more"+str(i)]["ops"] for i in range(1,5)]
    # Count all one- and two-group cases separately. For any longer
    # continuation use a 3 or 4 base plus extra complete pairs.
    m1=w["more1"]
    m2=w["more2"]
    m4=w["even"]-m2
    m3=n-m1-m2-m4
    assert m1+m2+m3+m4==n and min(m1,m2,m3,m4)>=0
    assert m1+2*m2+3*m3+4*m4+2*w["extra_pairs"]==w["more"]
    total=v[1]*m1+v[2]*m2+v[3]*m3+v[4]*m4+(v[4]-v[2])*w["extra_pairs"]
    stock=base*n+7*(w["more"]-n+w["exact_multiple"])
    excess=max(0,total-stock-(fees+drop)*n)
    if w["clip"]:
        excess+=w["clip"]*(max(0,paths["clip"]["ops"]-base-fees)+rate["long"]/rate["issue"])
    return excess*rate["issue"]


def lowering(d,layout,z,x,w,book):
    free,save,cost=book
    u=z["issue"]
    arm="O4" if d.source=="O" else "F4h"
    a=PREV[layout][arm]
    r=a["paths"]
    g=STOCK[layout]["control"]["paths"]
    short=8*d.k+(r["short"]["ops"]-64)
    cost["branch alignment"]=max(0,short-8*d.k-4)*w["groups"]*u
    small=w["exits"]-w["selected"]
    addr=4 if d.source=="O" else 6
    upper=max(g[m]["ops"] for m in ("to64","to127"))
    cost["small excess"]=max(0,r["small"]["ops"]-upper-9-addr)*small*u
    drop=0 if d.length=="C" else 8
    # The same continuation prior is charged to the spelling-only
    # control except for the marker production allowed by fees.
    cost["long excess"]=extension(r,g["to191"]["ops"],addr,z,w,drop)
    regular=min(e["ops"] for e in a["crc"])
    jump=max(e["ops"] for e in a["crc"]) if d.seed!="Z" else 0
    if jump:
        cost["regular lowering"]=(regular-27)*x["h128_tile_full64"]*u
        cost["jump lowering"]=(jump-48)*x["h128_visits"]*u
    return short,jump


def price(b,d,items):
    q=total(items)
    gate="u16" if d.gate=="D" else GUARD[d.gate]
    t=total(items,gate+"_try")
    x=total(items,gate+"_ok")
    if d.gate=="D":
        # The dense comparison only claims the same known fit set.
        t=q
    w=section(x,ROOM[d.length]+str(d.k)+"_")
    assert w["exits"]+w["exact_long"]==x["long"]
    base=Plan(d.source,128,d.k,"Z" if d.seed=="Z" else "X",4)
    free,save,cost,rd,mul=crc_price(b,base,x)
    book=(free,save,cost)
    dispatch(base,b.rates,q,x,w,book)
    footprint=sources(base,b.rates,x,w,book)
    build(d,b.rates,q,t,x,w,book)
    mul-=seed(d,b.rates,t,x,book)
    short,jump=lowering(d,b.layout,b.rates,x,w,book)
    risk={"U":"late compaction","N":"native admission","D":"extra dependent load"}[d.gate]
    note={"Z":"spelling attribution only","C":"CRC per word and scalar tail",
          "W":"power read and partial vector","I":"rolling comparison and abandoned raw work"}
    b.price(d.key,d.name,free,save,cost,risk,note[d.seed])
    e=b.entries[d.key]
    e.update(blocks=x["blocks"],attempted=t["blocks"],eligible_bytes=x["output"],
             groups=w["groups"],read_fraction_saved=rd/q["output"],
             multiply_fraction_saved=mul/(8*q["crc_steps"]),short_ops=short,jump_ops=jump,
             extra_slab=footprint,continuations=w["selected"])
    return e


def main():
    items=rows()
    q=total(items)
    assert q["blocks"]==117
    entries={}
    for layout in SHAPES:
        b=Ledger(q["output"],layout)
        for plan in proposals():
            price(b,plan,items)
        entries[layout]=b.entries
    records=ranking(entries)
    for r in records:
        e=entries["D"][r["tag"]]
        for key in ("blocks","attempted","eligible_bytes","groups","read_fraction_saved",
                    "multiply_fraction_saved","extra_slab","continuations"):
            r[key]=e[key]
        r["eligible"] &= (e["read_fraction_saved"]>=0.20 and e["multiply_fraction_saved"]>=0.20)
    stream=io.StringIO()
    writer=csv.DictWriter(stream,fieldnames=list(records[0]),delimiter="\t",lineterminator="\n")
    writer.writeheader()
    for r in records:
        writer.writerow({k:f"{v:.8f}" if isinstance(v,float) else v for k,v in r.items()})
        print(f'{r["tag"]:9} {r["blocks"]:3} {r["free_D"]:6.2f} '
              f'{r["save_D"]:7.3f} {r["save_J"]:7.3f} {r["stress_J"]:7.3f} {r["eligible"]}')
    SAVE.mkdir(parents=True,exist_ok=True)
    (SAVE/"rank.tsv").write_text(stream.getvalue())
    (SAVE/"prices.json").write_text(json.dumps(entries,sort_keys=True,indent=1)+"\n")


if __name__=="__main__":
    main()
