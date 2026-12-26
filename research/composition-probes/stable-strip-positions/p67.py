"""P67. Recover both inlined strip loops including noncontiguous basic blocks."""
from collections import Counter
from pathlib import Path
import sys
import p4,p13,p14,p56,p63
from profile import save,sha,arcs
from score import EVENTS

FN="::induced_out_scratch_flat_with::<mibz2::open::endpoint::Narrow>"
# Addresses of the decision on positive I and of the first common
# id load after all arms. Check every included execution count.
SITES={
    'x72D':(0x7b6f9,0x7b9bb),'x72J':(0x7dfad,0x7e27b),
    'h81D':(0x7b7a9,0x7bebe),'h81J':(0x7dfd9,0x7e74b),
    'k84D':(0x7bd58,0x7c00b),'k84J':(0x7e54e,0x7e80b),
}
S=375526
def parts(work,a,l):
    stem=f'{a}-worker-{l}'
    asm=p4.asm(work/(stem+'.asm'),FN)
    cg=work/(stem+'-train.cg')
    base=("H81" if a=="x72" else a.upper())+"/vs-x72/"
    def find(file):
        return [r for r in p13.table(base+file) if (r['arm'],r['layout'],r['split'])==(a,l,"train")]
    inp,=find("worker_inputs")
    assert sha(cg.read_bytes())==inp["simulation_sha256"]
    assert sha((work/"bin"/stem).read_bytes())==inp["binary_sha256"]
    pcs,children,labels=p14.read(cg,FN)
    order=sorted(asm)
    nxt=dict(zip(order,order[1:]))
    jumps={v:int(arg.split()[0],16) for v,(op,arg) in asm.items()
           if op.startswith("j") and not arg.startswith("*") and pcs[v]['Ir']}
    loops=[(x,v) for v,x in jumps.items() if asm[v][0]=="jne" and pcs[v]["Ir"]==S and v>x]
    assert len(loops)==2
    def fall(pc):
        return not asm[pc][0].startswith(("jmp","ret","ud2"))
    def walk(start,back):
        pending=[start]
        region=set()
        while pending:
            u=pending.pop()
            if u in region or not pcs[u]["Ir"]: continue
            region.add(u)
            if u==back: continue
            assert not asm[u][0].startswith(("ret","ud2"))
            if u in jumps: pending.append(jumps[u])
            if fall(u): pending.append(nxt[u])
        assert back in region and pcs[start]["Ir"]==S
        # Every executed direct branch entering the region from outside
        # must hit the header, likewise all potential live fallthroughs.
        assert not [(x,y) for x,y in jumps.items() if x not in region and y in region and y!=start]
        assert not [(x,y) for x,y in nxt.items() if pcs[x]["Ir"] and fall(x) and x not in region and y in region and y!=start]
        assert not any(children[pc]["Ir"] for pc in region)
        assert not any(asm[pc][0].startswith("j") and pc not in jumps for pc in region)
        return region
    L,F=[walk(*entry) for entry in loops]
    assert L.isdisjoint(F)
    first,last=loops[1]
    branch,install=SITES[a+l]
    assert asm[branch][0]=="jbe" and pcs[nxt[branch]]['Ir']==245713
    rank={k for k in F if first<=k<=branch}
    close={k for k in F if install<=k<=last}
    assert branch in rank and install in close and not rank&close
    assert all(pcs[k]["Ir"]==S for k in rank|close)
    def count(region):
        c=Counter()
        for pc in region:
            c.update(pcs[pc])
            if p4.category(*asm[pc])=="stack_operand": c["stack"]+=pcs[pc]["Ir"]
        return c
    result={"L":count(L),"F_rank":count(rank),"S_install":count(close),
            "F_other":count(F-(rank|close)),"F":count(F)}
    allsites={pc for pc in asm if pcs[pc]["Ir"]}
    assert all(not c["Ir"] or pc in allsites for pc,c in pcs.items())
    result["kernel_rest"]=count(allsites-L-F)
    nested=Counter()
    bm=Counter()
    for pc,c in children.items():
        if c['Ir']:
            (bm if labels[pc].endswith("::eliminate_narrow_bm8_avx2") else nested).update(c)
    assert bm['Ir']>0
    result['eliminate']=bm
    result['other_callees']=nested
    kernel=sum((result[s] for s in ("L","F","kernel_rest","eliminate","other_callees")),Counter())
    keys,summary=arcs(cg)
    assert keys==["calls"]+EVENTS
    full=Counter()
    for row in find("worker_arcs"):
        assert summary[row['arc']]==[int(row[k]) for k in keys]
        full.update({k:int(row[k]) for k in EVENTS})
    result["outside"]=Counter({k:full[k]-kernel[k] for k in EVENTS})
    assert all(v>=0 for v in result["outside"].values())
    result["total"]=full
    result["rest"]=result["outside"]+result["kernel_rest"]+result["other_callees"]
    assert all(sum(result[s][k] for s in ("L","F","rest","eliminate"))==full[k] for k in EVENTS)
    return result,[a,l,*[hex(v) for pair in loops for v in pair],hex(branch),hex(install),
                   len(L),len(F),sum(not first<=v<=last for v in F),len(rank),len(close)]

def main(work,out):
    rows=[]
    checks=[]
    effects=[]
    def fmt(c):
        return [c[k] for k in EVENTS]+[c["stack"],*p56.components(c),sum(p56.components(c))]
    for l in "DJ":
        ctrl=None
        for a in ("x72","h81","k84"):
            parts_here,check=parts(work,a,l)
            checks.append(check)
            if ctrl is None: ctrl=parts_here
            for name,c in parts_here.items():
                rows.append([a,l,name,*fmt(c)])
                if a=="x72": continue
                diff=p63.difference(c,ctrl[name])
                effects.append([a,l,name,*fmt(diff)])
                if name in ("L","F","rest","eliminate"): print(a,l,name,diff["Ir"],diff["Bcm"],sum(p56.components(diff)))
            if a!="x72":
                score=next(r for r in p13.table(a.upper()+"/vs-x72/worker_score") if r["layout"]==l and r["scope"]=="train-total")
                assert float(score["U_candidate"])==p14.units(parts_here["total"])
                assert float(score["U_x72"])==p14.units(ctrl["total"])
    out.mkdir(parents=True)
    names=["arm","layout","scope"]+EVENTS+"stack_self issue branches data I1 U".split()
    save(out/"self.tsv",names,rows)
    save(out/"delta.tsv",names,effects)
    save(out/"sites.tsv","arm layout L_entry L_back F_entry F_back I_decision S_install L_size F_size F_outside rank close".split(),checks)
if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
