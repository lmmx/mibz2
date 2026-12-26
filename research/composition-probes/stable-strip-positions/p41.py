"""P41. Account for each paid arm's projection and unrelated work separately."""
from collections import Counter
from pathlib import Path
import sys

import p13,p14,profile
from profile import save,sha
from score import EVENTS

EXTRA={"gather":"retained::Project>::gather", "inverse":"retained::Project>::inverse",
       "resolution":"interval_rle::Prefix>::positions",
       "scan":"interval_rle::scan_long_word_flags"}


def values(r):
    return Counter({k:int(r[k]) for k in EVENTS})


def composition(work,arm,layout):
    folder=arm.upper()
    read=lambda x:[r for r in p13.table(x) if r["layout"]==layout]
    costs={r["stage"]:values(r) for r in read(folder+"/parts")}
    file=work/f"{arm}-sim-{layout}-wiki-217.cg"
    assert sha(file.read_bytes())==read(folder+"/inputs")[0]["simulation_sha256"]
    profile.LABEL.update(EXTRA)
    keys,m=profile.arcs(file)
    calls={t:m[t][0] for t in EXTRA}
    assert keys[1:]==EVENTS
    c={t:Counter(dict(zip(EVENTS,m[t][1:]))) for t in EXTRA}
    # To reject hidden extra parent calls verify child attribution in
    # both directions, with PCs counted before subtracting the children.
    for parent,child in (("::position_nodes","gather"),(EXTRA["gather"],"inverse"),
                         (p14.EDIT,"resolution")):
        ops,arcs,names=p14.read(file,parent)
        actual=Counter()
        for pc,name in names.items():
            if name.endswith(EXTRA[child]):
                actual.update(arcs[pc])
        assert actual==c[child]
        total=sum(ops.values(),Counter())+sum(arcs.values(),Counter())
        base=c["gather"] if parent==EXTRA["gather"] else costs["nodes" if child=="gather" else "edit"]
        assert all(total[k]==base[k] for k in EVENTS)
    parts={"gather_less_inverse":(calls["gather"],c["gather"].copy()),
           "inverse":(calls["inverse"],c["inverse"]),
           "resolve":(calls["resolution"],c["resolution"]),
           "old_scan":(calls["scan"],c["scan"]),
           "nodes_less_gather":(117,costs["nodes"].copy()),
           "edit_less_resolve":(117,costs["edit"].copy())}
    parts["gather_less_inverse"][1].subtract(c["inverse"])
    parts["nodes_less_gather"][1].subtract(c["gather"])
    parts["edit_less_resolve"][1].subtract(c["resolution"])
    assert all(min(v.values())>=0 for n,v in parts.values())
    assert sum((v for k,(n,v) in parts.items() if k in ("gather_less_inverse","inverse","nodes_less_gather")),Counter())==costs["nodes"]
    assert parts["edit_less_resolve"][1]+c["resolution"]==costs["edit"]
    table=[[arm,layout,k,n,*[v[t] for t in EVENTS],p14.units(v) if v["Ir"] else 0] for k,(n,v) in parts.items()]
    old={r["stage"]:values(r) for r in read("Q3/parts")}
    ir=parts["nodes_less_gather"][1]["Ir"]-old["nodes"]["Ir"]
    compare={v["scope"]:v for v in read(folder+"/vs-q3/score")}
    def diff(k):
        return float(compare[k]["U_q3"])-float(compare[k]["U_candidate"])
    issue=int(compare["eliminate"]["delta_Ir"])/4
    # Positive means a saving. The full non-issue difference in BM8 is
    # a second sensitivity alongside holding just its branch credit fixed.
    branch=-14*(int(compare["eliminate"]["delta_Bcm"])+int(compare["eliminate"]["delta_Bim"]))
    mem=diff("eliminate")+issue
    hot=375526*12*.022*4.881
    excess=diff("coordinates")-hot
    original=diff("middle")
    worker=float(next(r for r in read("P37/credit"))["gate"])/.0015
    solve=p14.units(c["inverse"])+p14.units(c["resolution"])
    tests=[arm,layout,ir,solve,original,issue,branch,mem,excess,
           original-branch,original-mem,original-excess,original-branch-excess,
           original-mem-excess,.0015*worker]
    tests=[v if type(v)!=float else round(v,2) for v in tests]
    return table,tests


def main(work,arm,out):
    details=[]
    tests=[]
    for l in "DJ":
        tab,nums=composition(work,arm,l)
        details.extend(tab)
        tests.append(nums)
        for row in tab:
            print(*row[:5],row[-1])
        print(*nums)
    out.mkdir(exist_ok=True,parents=True)
    save(out/(arm+"-parts.tsv"),["arm","layout","part","calls",*EVENTS,"U"],details)
    save(out/(arm+"-tests.tsv"),"arm layout Ir_extra solve middle BM8_issue branch all_misses copy_excess less_branch less_misses less_copy less_branch_copy less_misses_copy gate".split(),tests)


if __name__=="__main__":
    work,arm,out=sys.argv[1:]
    main(Path(work),arm,Path(out))
