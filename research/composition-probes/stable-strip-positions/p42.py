"""P42. Partition the paid training listings and project child branches."""
from collections import Counter,defaultdict
from pathlib import Path
import sys

import p4,p6,p13,p14,p17,p41
from profile import save,sha
from score import EVENTS

# First L, end L, first F, end F. Boundaries: cmp before Starts
# through fall through, Y store and lookup on the new tail. Ranges
# half open. Preserve the common rank and G/I predicates in the loops.
REGIONS={
 ("f01","D"):(0x889b0,0x88c57,0x88e00,0x88f1d,0x889ff,0x88ac0,0x88ed4,0x88f0b),
 ("f01","J"):(0x8bc20,0x8bed4,0x8c090,0x8c1b2,0x8bc6f,0x8bd30,0x8c169,0x8c1a0),
 ("f03","D"):(0x88960,0x88bf3,0x88db0,0x88ea3,0x889ae,0x88a66,0x88e84,0x88e90),
 ("f03","J"):(0x8bc00,0x8beab,0x8c070,0x8c169,0x8bc4e,0x8bd16,0x8c14a,0x8c156),
}
# Repeated Y[next] > z, progress, other guard in the loop.
PROBE={
 ("f01","D"):(0x8b551,0x8b537,0x8b546),
 ("f01","J"):(0x8e985,0x8e967,0x8e976),
 ("f03","D"):(0x8b418,0x8b3f7,0x8b406),
 ("f03","J"):(0x8e858,0x8e837,0x8e846),
}


def emitted(w,arm,l,fn):
    stem=w/f"{arm}-sim-{l}"
    path=Path(str(stem)+"-wiki-217.cg")
    row,=[r for r in p13.table(arm.upper()+"/inputs") if r["layout"]==l]
    assert sha(path.read_bytes())==row["simulation_sha256"]
    a=p4.asm(stem.with_suffix(".asm"),fn)
    ops,calls,_=p14.read(path,fn)
    if fn==p41.EXTRA["inverse"]:
        ref,=[r for r in p13.table("P41/"+arm+"-parts") if r["part"]=="inverse" and r["layout"]==l]
    else:
        ref,=[r for r in p13.table(arm.upper()+"/parts") if r["stage"]=="nodes" and r["layout"]==l]
    assert sum(ops.values(),Counter()) + sum(calls.values(),Counter())==p41.values(ref)
    return a,ops


def nodes(w,arm,l):
    a,ops=emitted(w,arm,l,p6.FN if arm=="q3" else "::position_nodes")
    if arm=="q3":
        control=p4.asm(w/f"stock-sim-{l}.asm",p6.FN)
        assert list(p17.relative_text(control))==list(p17.relative_text(a))
        shift=min(a)-min(control)
        i,j,k,m,_,_,_,_,b,c=[pc+shift for pc in p6.LIMITS[l]]
        y=z=0
    else:
        i,j,k,m,b,c,y,z=REGIONS[arm,l]
    for begin,end in ((i,j),(k,m)):
        back=max(pc for pc in a if pc<end)
        assert a[back][0].startswith("j") and int(a[back][1].split()[0],16)==begin
        assert ops[back]["Bc"]==p6.S
    out=defaultdict(Counter)
    for pc,v in sorted(ops.items()):
        op,arg=a[pc]
        if p4.category(op,arg)=="stack_operand":
            v["stack"]+=v["Ir"]
        section="L" if i<=pc<j else "F" if k<=pc<m else "other"
        out[section].update(v)
        out["all"].update(v)
        if b<=pc<c:
            assert section=="L"
            out["boundary"].update(v)
        if y<=pc<z:
            assert section=="F"
            out["mass"].update(v)
    for key,phase in (("net-L","L"),("net-F","F")):
        out[key]=out[phase].copy()
        out[key].subtract(out["boundary" if phase=="L" else "mass"])
        assert min(out[key].values())>=0
    return out


# Entry into record, overlap window tests, hit insertion, pop.
WINDOW={
 ("f01","D"):(0x8b6a0,0x8b6da,0x8b750,0x8b79a),
 ("f01","J"):(0x8ead0,0x8eb12,0x8eb90,0x8ebda),
 ("f03","D"):(0x8b510,0x8b550,0x8b5d0,0x8b61f),
 ("f03","J"):(0x8e950,0x8e992,0x8ea10,0x8ea5f),
}


def inverse(w,arm,l):
    a,ops=emitted(w,arm,l,p41.EXTRA["inverse"])
    key,progress,bounds=PROBE[arm,l]
    assert a[key][0]=="ja" and a[progress][0]=="jbe" and a[bounds][0]=="jae"
    out=defaultdict(Counter)
    lo,check,pack,hi=WINDOW[arm,l]
    sites=[]
    for pc,v in sorted(ops.items()):
        op,arg=a[pc]
        group="magnitude" if pc==key else "progress" if pc==progress else (
            "guard" if v["Bc"] and p4.failure(a,pc)
            else "overlap" if check<=pc<pack
            else "record" if lo<=pc<hi else "traversal")
        if op.startswith("cmov"):
            v["select"]=v["Ir"]
        for name in (group,"all"):
            out[name].update(v)
        if v["Bc"] or v["select"]:
            sites.append([arm,l,hex(pc),group,op,arg.split()[0],v["Bc"],v["Bcm"],v["select"]])
    assert all(ops[k]["Bc"]==58618 for k in (key,progress,bounds))
    return out,sites


def main(w,d):
    detail,sites,changes,selections=[],[],[],[]
    for l in "DJ":
        control=nodes(w,"q3",l)
        for arm in ("q3","f01","f03"):
            n=control if arm=="q3" else nodes(w,arm,l)
            for key,v in n.items():
                detail.append([arm,l,key,*[v[k] for k in EVENTS],v["stack"],p14.units(v) if v["Ir"] else 0])
            if arm=="q3":
                continue
            def delta(section,event):
                return n[section][event]-control[section][event]
            extra=delta("all","stack")
            irr=delta("net-L","Ir")+delta("net-F","Ir")
            checks=[arm,l,delta("L","stack"),delta("F","stack"),extra,
                    round(delta("L","stack")/extra,6),delta("L","Ir"),delta("F","Ir"),
                    delta("boundary","Ir"),delta("mass","Ir"),irr,round(irr/p6.S,4)]
            changes.append(checks)
            print(*checks)
            split,listing=inverse(w,arm,l)
            sites.extend(listing)
            for g,b in split.items():
                selections.append([arm,l,g,b["Bc"],b["Bcm"],b["select"],14*b["Bcm"]])
            print(arm,l,[(k,v["Bcm"]) for k,v in split.items()])
    d.mkdir(parents=True,exist_ok=True)
    save(d/"loops.tsv",["arm","layout","region",*EVENTS,"stack","U"],detail)
    save(d/"change.tsv","arm layout L_stack F_stack stack fraction L_Ir F_Ir boundary_Ir mass_Ir net_Ir net_per_strip".split(),changes)
    save(d/"sites.tsv","arm layout pc category op target Bc Bcm cmov".split(),sites)
    save(d/"selection.tsv","arm layout category Bc Bcm cmov miss_U".split(),selections)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
