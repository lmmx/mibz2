"""P57. Partition the recorded X72 and F03 node traversals, without rebuilding."""
from collections import Counter,defaultdict
from pathlib import Path
import sys
import p4,p13,p14
from profile import save,sha
from score import EVENTS

# Half-open ranges. First complete L and F loops only. Tails are separate.
LOOPS={
    "f03D":(0x88960,0x88bf3,0x88db0,0x88ea3),
    "f03J":(0x8bc00,0x8beab,0x8c070,0x8c169),
    "x72D":(0x88e20,0x89081,0x89290,0x89adf),
    "x72J":(0x8c090,0x8c31a,0x8c540,0x8cdc6),
}
# First instruction at each label or separate basic block reached by the
# ordered merge. The ordinary G range includes the save/restore of state
# across insertion. Bound tests and jumps belong to their enclosing path.
DETAIL=[
    (0x88e20,0x8c090,"L_before"),
    (0x88f3b,0x8c1cb,"G_test"),
    (0x88f40,0x8c1d0,"G_descriptor"),
    (0x88fa0,0x8c230,"G_zero"),
    (0x88fa5,0x8c235,"S_scatter"),
    (0x89081,0x8c31a,"between"),
    (0x89290,0x8c540,"F_rank"),
    (0x892c5,0x8c575,"positive_I"),
    (0x89300,0x8c5b0,"spent_G"),
    (0x8930f,0x8c5bf,"earlier_G"),
    (0x89314,0x8c5c5,"GC"),
    (0x8933a,0x8c5eb,"GC_extend"),
    (0x89380,0x8c630,"G_insert"),
    (0x89470,0x8c730,"GC_new"),
    (0x894f1,0x8c7b6,"G_advance"),
    (0x89526,0x8c7f1,"end_compare"),
    (0x8952f,0x8c7fa,"earlier_I"),
    (0x8953f,0x8c80a,"IC"),
    (0x89556,0x8c829,"IC_extend"),
    (0x89590,0x8c860,"I_zero"),
    (0x895b0,0x8c880,"tie"),
    (0x895c1,0x8c891,"TC"),
    (0x895d7,0x8c8a9,"TC_extend"),
    (0x89612,0x8c8e5,"I_insert"),
    (0x8969b,0x8c977,"excess"),
    (0x896a1,0x8c97d,"G_then_C"),
    (0x897d0,0x8caac,"IC_new"),
    (0x89850,0x8cb2f,"TC_new"),
    (0x898fd,0x8cbdd,"I_then_C"),
    (0x899e7,0x8ccc8,"T_advance_check"),
    (0x899fc,0x8ccdd,"T_advance"),
    (0x89a54,0x8cd35,"F_recover"),
    (0x89a6b,0x8cd4c,"S_install"),
]
STARTS=tuple("setup L between F close".split())

def audit(work,arm,layout):
    name=arm+"-sim-"+layout
    key=arm+layout
    inp=work/f"{name}-wiki-217.cg"
    wanted=next(v for v in p13.table(arm.upper()+"/inputs") if v["layout"]==layout)
    assert sha(inp.read_bytes())==wanted["simulation_sha256"]
    suffix="::position_nodes"
    asm=p4.asm(work/(name+".asm"),suffix)
    ops,children,_=p14.read(inp,suffix)
    lim=LOOPS[key]
    assert all(x in asm for x in lim)
    index="DJ".index(layout)
    detail={v[index]:v[2] for v in DETAIL} if arm=="x72" else {}
    assert all(pc in asm for pc in detail)
    sites=defaultdict(Counter)
    lines=defaultdict(Counter)
    total=Counter()
    for pc,(op,arg) in sorted(asm.items()):
        if not ops[pc]["Ir"]: continue
        label=STARTS[sum(pc>=x for x in lim)]
        site=label
        if label in ("L","F") and detail:
            site=detail[max(x for x in detail if pc>=x)]
        v=ops[pc].copy()
        if p4.category(op,arg)=="stack_operand":
            v["stack"]=v["Ir"]
        v["child"]=children[pc]["Ir"]
        v.update(children[pc])
        total.update(v)
        lines[label].update(v)
        sites[site].update(v)
        if detail.get(pc)==site:
            sites[site]["arrivals"]+=ops[pc]["Ir"]
    old=next(v for v in p13.table(arm.upper()+"/parts") if v["layout"]==layout and v["stage"]=="nodes")
    assert all(total[k]==int(old[k]) for k in EVENTS)
    assert sum(v["Ir"] for v in sites.values())==total["Ir"]
    return lines,sites

def main(work,out):
    out.mkdir(parents=True,exist_ok=True)
    rows=[]
    detail=[]
    differences=[]
    def fmt(line):
        issue=.25*line["Ir"]
        branches=14*(line["Bcm"]+line["Bim"])
        data=line["D1mr"]+line["D1mw"]+4*(line["DLmr"]+line["DLmw"])
        u=issue+branches+data+8*line["I1mr"]
        return [line[x] for x in EVENTS+["stack","child"]]+[issue,branches,data,u]
    for l in "DJ":
        delta=defaultdict(Counter)
        for a in ("f03","x72"):
            lines,sites=audit(work,a,l)
            for k,v in lines.items():
                rows.append([l,a,k,*fmt(v)])
                if a=="f03": delta[k].subtract(v)
                else: delta[k].update(v)
            if a=="x72":
                for k,v in sites.items():
                    n=v["arrivals"]
                    detail.append([l,k,n,round(v["Ir"]/n,3) if n else "",*fmt(v)])
        for k,v in delta.items():
            differences.append([l,k,*fmt(v)])
            print(l,k,v["Ir"],v["stack"],fmt(v)[-1])
    ev=EVENTS+"stack child issue branches data U".split()
    save(out/"passes.tsv",["layout","arm","pass"]+ev,rows)
    save(out/"delta.tsv",["layout","pass"]+ev,differences)
    save(out/"sites.tsv",["layout","site","arrivals","mean_Ir"]+ev,detail)

if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
