"""F13. Correct F12 against paired machine code. No clocks or timings."""
import argparse
import json
from pathlib import Path

from admission import total
from direct import ARMS
from direct_checks import SAVE,estimates,inspect
from lab import FLAGS
from ordinals import section
from prices import ANCHOR,Ledger,X1,wall
from seal_prices import Direct,extension,price


def audit(arm,layout,split,report,paths,prod):
    rows=estimates(split)
    q=total(rows)
    x=total(rows,"u16_ok")
    t=total(rows,"u16_try")
    w=section(x,"whole8_")
    b=Ledger(q["output"],layout)
    p=b.rates
    u=p["issue"]
    scale=X1/b.output/1e6
    design=Direct(arm[0],arm[1])
    paper=price(b,design,rows)
    if split=="train":
        old=json.loads((SAVE.parent/"f12/prices.json").read_text())[layout][arm]
        assert paper==old
    assert report["arm"]==arm and report["split"]==split
    for key in (arm,"control"):
        assert paths[key]["binary"]==prod[key]["binary"]
    route=paths[arm]
    c=paths["control"]["paths"]
    a=route["paths"]
    work=report["counts"]
    assert a["clip"] is None
    assert all(v is None or not v["calls"] for v in a.values())
    assert not any("memcpy" in v for v in route["page_calls"])
    assert c["short"]["ops"]==11
    assert min(i["ops"] for i in paths["control"]["crc"])==27
    def extra(key,value):
        return max(0,value-paper["added"][key])
    def cpu(x):
        return x*u*scale
    def estimate():
        return ANCHOR-wall(paper["cost"]["removed"],paper["cost"]["added"]+sum(debit.values()))
    addr=4 if arm[0]=="O" else 6
    regular=min(i["ops"] for i in route["crc"])
    jump=max(i["ops"] for i in route["crc"])
    assert all(i["shuffles"]==4 and i["swaps"]==0 for i in route["crc"])
    debit={
        "short excess":cpu(max(0,a["short"]["ops"]-paper["short_ops"])*w["groups"]),
        "small exit excess":extra("small excess",cpu(max(0,a["small"]["ops"]
            -max(c["to64"]["ops"],c["to127"]["ops"])-9-addr)*(w["exits"]-w["selected"]))),
        "continuation excess":extra("long excess",extension(a,c["to191"]["ops"],addr,p,w)*scale),
        "regular excess":cpu(max(0,regular-27)*work["full64"]),
        "jump excess":cpu(max(0,jump-paper["jump_ops"])*work["jump64"]),
    }
    kernel=estimate()
    loops=route["seeds"]
    assert all(i["shuffles"]==i["multiply"]/2 and i["compares"]==i["movemasks"]
               for i in loops)
    normal=max(i["per_vector"] for i in loops if not i["compares"])
    shared=max((i["per_vector"] for i in loops if i["compares"]),default=0)
    assert (shared>0)==(arm[1]=="I")
    together=t["sq_vec129"] if shared else 0
    assert work["weighted_vectors"]==x["late_vec129"]+(t if shared else x)["sq_vec129"]
    debit["weighted excess"]=cpu(max(0,normal-13)*(work["weighted_vectors"]-together))
    debit["joined excess"]=cpu(max(0,shared-23)*together)
    hot=prod[arm]["paths"]
    cold=prod["control"]["paths"]
    # The original 2 mode instructions apply to every band. Short
    # insertions already have 19 more. Debit their excess by width.
    # On LONGs charge even repeated hits the excess of the fresh
    # hash miss if above 2. The unique LONG setup still costs six.
    actual={}
    for k,v in hot.items():
        ref="long" if k=="selected" else k
        actual[k]=v["ops"]-cold[ref]["ops"]
    scans=t["scan_short"]
    assert 0<=scans<=t["sq_short_bands"]
    debit["literal excess"]=cpu(max(0,actual["literal"]-2)*t["sq_literal_bands"])
    debit["short insert excess"]=cpu(max(0,actual["short"]-21)*(t["sq_short_bands"]-scans))
    debit["SWAR insert excess"]=cpu(max(0,actual["swar"]-21)*scans)
    # Two per band and six per fresh LONG are already in 'seal mode'.
    debit["LONG excess"]=cpu(max(0,(actual["long"]-2)*t["sq_long_bands"]
                            +max(0,actual.get("selected",0)-actual["long"])*work.get("joined_words",0)
                            -6*t["old_long"]))
    corrected=estimate()
    stress=ANCHOR-wall(0.90*paper["cost"]["removed"],
                       1.25*(paper["cost"]["added"]+sum(debit.values())))
    eligible=(report["read_saving"]>=0.20 and report["poly_saving"]>=0.20 and corrected>0)
    return dict(split=split,arm=arm,layout=layout,prior=paper["saved_ms"],
                kernel=kernel,corrected=corrected,stress=stress,debits=debit,
                short=a["short"]["ops"],small=a["small"]["ops"],more1=a["more1"]["ops"],
                seed=normal,joined=shared,producer_differences=actual,
                read_saving=report["read_saving"],multiply_saving=report["poly_saving"],
                eligible=eligible,regular=regular,jump=jump)


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--arm",nargs="+",choices=ARMS,default=ARMS)
    p.add_argument("--routes",type=Path,default=SAVE/"routes.json")
    p.add_argument("--producer",type=Path,default=SAVE/"producer.json")
    p.add_argument("--summary",action="store_true")
    a=p.parse_args()
    routes=json.loads(a.routes.read_text())
    prod=json.loads(a.producer.read_text())
    results=[]
    for arm in a.arm:
        for split in ("train","held"):
            report=inspect(arm,"aot","D",split)
            for layout in FLAGS:
                row=audit(arm,layout,split,report,routes[layout],prod[layout])
                results.append(row)
                if a.summary:
                    print(arm,layout,split,*(round(row[k],4) for k in
                          ("prior","kernel","corrected","stress")),row["eligible"])
    if not a.summary:
        print(json.dumps(results,indent=1,sort_keys=True))


if __name__=="__main__":
    main()
