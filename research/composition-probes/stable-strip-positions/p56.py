"""P56. Interpret single paid traces. No host measurements or repeated simulation."""
from pathlib import Path
import sys
import p13,p14
from profile import save


def attribution(arm,layout):
    ref=p13.table("F03/parts")
    own=p13.table(arm.upper()+"/parts")
    def load(r):
        return {(v["stage"],k):int(v[k]) for v in r if v["layout"]==layout for k in v if k not in ("layout","stage")}
    old,new=map(load,(ref,own))
    assert set(old)==set(new)
    d={k:new[k]-old[k] for k in old}
    terms=[]
    totals={}
    for row in ref:
        if row["layout"]!=layout: continue
        scope=row["stage"]
        delta={k:v for (s,k),v in d.items() if s==scope}
        charge=components(delta)
        before=p14.units({k:old[scope,k] for k in delta})
        after=p14.units({k:new[scope,k] for k in delta})
        assert abs(sum(charge)-after+before)<.01
        totals[scope]=sum(charge)
        terms.append([layout,scope,*charge,totals[scope]])
    means=lambda table,**crit:next(v for v in p13.table(table) if all(v[t]==m for t,m in crit.items()))
    if arm=="x72":
        shape=means("P44/summary",layout=layout,rule="aligned_gi")
        cost=float(shape["saved"])
        removed=float(shape["issue"])*4
        predicted=means("P54/summary",rule="X72",order="G_first")
        count=.7*int(predicted["total_split"])+.3*int(predicted["total_split_h"])
    else:
        assert arm=="c71"
        shape=means("P49/gross",layout=layout,rule="unit",inner="1")
        cost=float(means("P52/gross",layout=layout,rule="end")["elim"])
        removed=4*float(shape["issue"])*79440/79437
        predicted=means("P52/summary",rule="end")
        count=.7*int(predicted["nested"])+.3*int(predicted["nested_h"])
    whole=sum(totals.values())
    incidental=d["eliminate","Ir"]+removed
    saved=totals["bottom"]+totals["seal"]
    data=next(v[4] for v in terms if v[1]=="nodes")
    delta=d["nodes","Bcm"]
    assert abs(whole-float(means(arm.upper()+"/vs-f03/score",scope="middle",layout=layout)["U_candidate"])+
               float(means(arm.upper()+"/vs-f03/score",scope="middle",layout=layout)["U_f03"]))<.1
    result=[layout,round(count,1),delta,round(delta/count,6),data,round(removed),
            round(incidental),round(cost,1),totals["eliminate"],saved,totals["wire"],whole,
            whole-min(0,totals["wire"]),round(whole-totals["eliminate"]-cost,1),
            round(whole-min(0,totals["wire"])-totals["eliminate"]-cost,1)]
    return terms,result


def components(v):
    return [v["Ir"]/4,14*(v["Bcm"]+v["Bim"]),
            v["D1mr"]+v["D1mw"]+4*(v["DLmr"]+v["DLmw"]),8*v["I1mr"]]


def main(arm,out):
    rows=[]
    table=[]
    for l in "DJ":
        detail,result=attribution(arm,l)
        rows+=detail
        table.append(result)
        print(*result)
    save(out/"costs.tsv","layout scope issue branches data instruction U".split(),rows)
    save(out/"attribution.tsv",("layout predicted_Bcm added_Bcm ratio node_data removed_Ir extra_Ir prior_elim "+
        "elim bottom_seal wire middle strip_wire restore_rate both").split(),table)

if __name__=="__main__":
    main(sys.argv[1],Path(sys.argv[2]))
