"""P63. Account for the gap visit, S install and common elimination on the frozen traces."""
from collections import Counter,defaultdict
from pathlib import Path
import sys
import p4,p13,p14,p56,p57
from profile import save,sha
from score import EVENTS

# Half-open main L, F loops. Also the first instruction *after* the
# conditional I branch, and the common S install entry after all paths.
# K84 has separate id checks and reloads on both arms in F_other.
RANGES={
    "h81D":(0x88dd0,0x88fd0,0x89250,0x899ca,0x89289,0x8994c),
    "h81J":(0x8c030,0x8c230,0x8c4d0,0x8cc9d,0x8c50d,0x8cc1b),
    "k84D":(0x88d90,0x88f93,0x89220,0x89c55,0x89269,0x89bd9),
    "k84J":(0x8bff0,0x8c216,0x8c4b0,0x8cf3c,0x8c4fa,0x8cebc),
}

def difference(after,before):
    ans=Counter(after)
    ans.subtract(before)
    return ans

def read(w,a,l):
    name=a+"-sim-"+l
    cg=w/(name+"-wiki-217.cg")
    entry=next(z for z in p13.table(a.upper()+"/inputs") if z["layout"]==l)
    assert sha(cg.read_bytes())==entry["simulation_sha256"]
    symbol="::position_nodes"
    asm=p4.asm(w/(name+".asm"),symbol)
    body,calls,_=p14.read(cg,symbol)
    lp=RANGES[a+l]
    assert all(i in asm for i in lp)
    assert all(body[i]["Ir"]==375526 for i in (lp[0],lp[2],lp[5]))
    assert body[lp[4]]["Ir"]==245713
    places=defaultdict(Counter)
    for pc,(op,arg) in sorted(asm.items()):
        if not body[pc]['Ir']: continue
        row=body[pc].copy()
        if p4.category(op,arg)=="stack_operand": row['stack']=row['Ir']
        row['child']=calls[pc]['Ir']
        row.update(calls[pc])
        scope=p57.STARTS[sum(pc>=z for z in lp[:4])]
        if scope=="F":
            places['F_rank' if pc<lp[4] else 'S_install' if pc>=lp[5] else 'F_other'].update(row)
        places[scope].update(row)
    places['nodes']=sum((places[s] for s in p57.STARTS),Counter())
    assert sum((places[s] for s in ("F_rank","S_install","F_other")),Counter())==places['F']
    return places

def main(work,arm,out):
    assert arm in ('h81','k84')
    rows=[]
    effects=[]
    table=[]
    fields=EVENTS+["stack","child"]
    costs=["issue","branches","data","I1","U"]
    def fmt(x):
        comp=p56.components(x)
        return [x[k] for k in fields]+comp+[sum(comp)]
    for l in 'DJ':
        old,sites=p57.audit(work,"x72",l)
        old['nodes']=sum((old[s] for s in p57.STARTS),Counter())
        for k in ('F_rank','S_install'): old[k]=sites[k]
        old['F_other']=difference(old['F'],old['F_rank']+old['S_install'])
        own=read(work,arm,l)
        delta={}
        for scope in old:
            x,y=old[scope],own[scope]
            delta[scope]=difference(y,x)
            rows.extend([[l,scope,a,*fmt(d)] for a,d in (('x72',x),(arm,y),('delta',delta[scope]))])
        def parts(a):
            return {r['stage']:Counter({e:int(r[e]) for e in EVENTS})
                    for r in p13.table(a.upper()+'/parts') if r['layout']==l}
        before,after=parts('x72'),parts(arm)
        assert set(before)==set(after)
        for k in EVENTS:
            assert old['nodes'][k]==before['nodes'][k] and own['nodes'][k]==after['nodes'][k]
        middle=Counter()
        for stage in before:
            effect=difference(after[stage],before[stage])
            effects.append([l,stage,*fmt(effect)])
            middle.update(effect)
        oldU,newU=map(lambda x:sum(fmt(v)[-1] for v in x.values()),(before,after))
        score=next(r for r in p13.table(arm.upper()+'/vs-x72/score') if r['layout']==l and r['scope']=='middle')
        assert oldU==float(score['U_x72']) and newU==float(score['U_candidate'])
        node=delta['nodes']
        downstream=difference(middle,node)
        downstream.subtract(difference(after['coordinates'],before['coordinates']))
        other_branches=fmt(difference(middle,delta['L']))[-4]
        total=fmt(middle)[-1]
        assert total==newU-oldU
        record=[l,fmt(delta['L'])[-1],fmt(delta['F'])[-1],fmt(node)[-1],downstream['Ir'],
                fmt(downstream)[-1],total,total+(-fmt(downstream)[-1]),total-other_branches,
                fmt(node)[-1]-fmt(difference(node,delta['L']))[-4]]
        table.append(record)
        print(*record)
    save(out/"loops.tsv",["layout","scope","case"]+fields+costs,rows)
    save(out/"costs.tsv",["layout","scope"]+fields+costs,effects)
    save(out/"attribution.tsv",("layout L F builder downstream_Ir downstream middle keep_producer "+
        "restore_branches builder_L_branches").split(),table)

if __name__=="__main__":
    w,arm,out=sys.argv[1:]
    main(Path(w),arm,Path(out))
