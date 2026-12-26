"""P69. Split L from byte seams and I, in both stage and worker instances."""
from collections import Counter,defaultdict
from pathlib import Path
import sys

import p4,p13,p14,p56,p63,p67
from profile import save,sha,arcs
from score import EVENTS


# Entry of L, its back jump and first instruction after F (before tail).
# V92 also records the marker decision. Validate counts on the saved trace.
SITES={
    "v92simD":(0x89410,0x896ee,0x8a3b7,0x89bac),
    "v92simJ":(0x8c630,0x8c924,0x8d653,0x8ce0c),
    "v92workerD":(0x7b740,0x7ba28,0x7d513,0x7cd3c),
    "v92workerJ":(0x7de90,0x7e1a0,0x7fdcd,0x7f5ac),
    "v91simD":(0x891e0,0x894c9,0x89fc9),
    "v91simJ":(0x8c450,0x8c740,0x8d310),
    "v91workerD":(0x7b630,0x7b944,0x7c45c),
    "v91workerJ":(0x7dde0,0x7e112,0x7ece5),
    'h81simD':(0x88dd0,0x88fca,0x899ca),
    'h81simJ':(0x8c030,0x8c22a,0x8cc9d),
    'h81workerD':(0x7ad70,0x7af67,0x7bf54),
    'h81workerJ':(0x7d540,0x7d747,0x7e7ea),
}


class Visits:
    """Walk all potentially live direct links to a verified exit."""
    def __init__(self,w,arm,l,what):
        sim=what=="sim"
        self.root=w
        self.arm=arm
        self.layout=l
        self.what=what
        self.site=SITES[arm+what+l]
        self.stem=arm+"-"+what+"-"+l
        cg=w/(self.stem+("-wiki-217" if sim else "-train")+".cg")
        fn="::position_nodes" if sim else p67.FN
        if sim:
            inp,=[r for r in p13.table(arm.upper()+"/inputs") if r['layout']==l]
        else:
            base=arm.upper()+("/vs-x72/" if arm=="h81" else "/vs-h81/")
            def find(f):
                return [r for r in p13.table(base+f) if
                        (r['arm'],r['layout'],r['split'])==(arm,l,"train")]
            inp,=find('worker_inputs')
        assert sha(cg.read_bytes())==inp["simulation_sha256"]
        assert sha((w/"bin"/self.stem).read_bytes())==inp["binary_sha256"]
        self.asm=p4.asm(w/(self.stem+'.asm'),fn)
        self.pcs,self.children,self.labels=p14.read(cg,fn)
        order=sorted(self.asm)
        self.nxt=dict(zip(order,order[1:]))
        self.live={v for v in self.asm if self.pcs[v]["Ir"]}
        assert not [v for v,c in self.pcs.items() if c["Ir"] and v not in self.live]
        self.links=defaultdict(list)
        for v in self.live:
            op,arg=self.asm[v]
            if op.startswith("j") and not arg.startswith("*"):
                d=int(arg.split()[0],16)
                if d in self.live: self.links[v].append(d)
            if not op.startswith(("jmp","ret","ud2")) and self.nxt.get(v) in self.live:
                self.links[v].append(self.nxt[v])
        def record(x):
            return Counter({k:int(x[k]) for k in EVENTS})
        if sim:
            sections={r["stage"]:record(r) for r in p13.table(arm.upper()+"/parts") if r["layout"]==l}
            self.total=sum(sections.values(),Counter())
            self.nodes=sections["nodes"]
            self.bm=sections["eliminate"]
            body=self.count(self.live,True)
            assert all(body[k]==self.nodes[k] for k in EVENTS)
        else:
            keys,summary=arcs(cg)
            assert keys==["calls"]+EVENTS
            self.total=Counter()
            for r in find("worker_arcs"):
                assert summary[r['arc']]==[int(r[k]) for k in keys]
                self.total.update(record(r))
            self.bm=sum((c for v,c in self.children.items() if
                         c["Ir"] and self.labels[v].endswith("::eliminate_narrow_bm8_avx2")),Counter())
            assert self.bm["Ir"]
            kernel=self.count(self.live,True)
            assert all(kernel[k]<=self.total[k] for k in EVENTS)
    def count(self,region,calls=False):
        x=Counter()
        for v in region:
            x.update(self.pcs[v])
            if calls: x.update(self.children[v])
            if p4.category(*self.asm[v])=="stack_operand": x["stack"]+=self.pcs[v]["Ir"]
        return x
    def walk(self,start,stop):
        region={stop}
        pending=[start]
        while pending:
            u=pending.pop()
            if u in region: continue
            region.add(u)
            assert self.links[u],(self.stem,hex(u),self.asm[u])
            pending+=self.links[u]
        region.remove(stop)
        assert any(stop in self.links[u] for u in region)
        outside=[(hex(x),hex(y)) for x in self.live-region
                 for y in self.links[x] if y in region and y!=start]
        assert not outside,(self.stem,outside)
        assert not any(self.children[q]["Ir"] for q in region)
        return region
    def profile(self):
        first,back,post,*marker=self.site
        assert self.asm[back][0].startswith("j") and first in self.links[back]
        assert self.pcs[first]["Ir"]==self.pcs[back]["Ir"]==375526
        middle=self.nxt[back]
        assert self.pcs[middle]["Ir"]==self.pcs[post]["Ir"]==117,(self.stem,hex(middle),self.pcs[middle]["Ir"],hex(post),self.pcs[post]["Ir"])
        L=self.walk(first,middle)
        F=self.walk(middle,post)
        assert L.isdisjoint(F)
        x,y=self.count(L),self.count(F)
        if self.arm=='h81':
            if self.what=="sim":
                ctrl=p63.read(self.root,self.arm,self.layout)
                assert x==ctrl["L"] and y==ctrl["between"]+ctrl["F"]
            else:
                ctrl,_=p67.parts(self.root,self.arm,self.layout)
                assert x==ctrl["L"]
                assert all(y[k]>=ctrl["F"][k] for k in EVENTS)
        mn=0
        if marker:
            k,=marker
            assert k in F and self.pcs[k]["Ir"]==245713+6726
            mn=self.pcs[k]["Bcm"]
        result={"L":x,"F":y,"visit":x+y,"eliminate":self.bm,"total":self.total}
        if self.what=="sim":
            result["nodes"]=self.nodes
            result["node_rest"]=p63.difference(self.nodes,x+y)
        result["rest"]=p63.difference(self.total,x+y+self.bm)
        result["rest"].pop("stack",None)
        assert all(result["rest"][k]>=0 for k in EVENTS)
        sites=[self.arm,self.layout,self.what,*map(hex,(first,back,middle,post)),len(L),len(F),
               (hex(marker[0]) if marker else "-"),mn]
        return result,sites


def bm_stack(w,a,l,what,bm):
    stem=a+'-'+what+'-'+l
    cg=w/(stem+("-wiki-217" if what=="sim" else "-train")+".cg")
    asm=p4.asm(w/(stem+".asm"),p4.HOT['bm8'])
    pcs,calls,_=p14.read(cg,p4.HOT["bm8"])
    full=sum(pcs.values(),Counter())+sum(calls.values(),Counter())
    assert all(full[k]==bm[k] for k in EVENTS)
    bm["stack"]=sum(pcs[k]["Ir"] for k,op in asm.items() if p4.category(*op)=="stack_operand")


def main(w,arm,out):
    assert arm in ("v91","v92")
    rows,summary,sites=[],[],[]
    def fmt(c):
        u=p56.components(c)
        return [c[k] for k in EVENTS+["stack"]]+[*u,sum(u)]
    for what in ("sim","worker"):
        for l in "DJ":
            data=[]
            for a in ("h81",arm):
                q=Visits(w,a,l,what)
                x,s=q.profile()
                sites.append(s)
                bm_stack(w,a,l,what,x["eliminate"])
                if what=="sim":
                    x["nodes"]["stack"]=q.count(q.live)["stack"]
                    x["node_rest"]["stack"]=x["nodes"]["stack"]-x["visit"]["stack"]
                data.append(x)
            old,new=data
            diff={key:p63.difference(new[key],old[key]) for key in old}
            for scope in diff:
                for desc,record in (("h81",old),(arm,new),("change",diff)):
                    rows.append([what,l,scope,desc,*fmt(record[scope])])
            scope,table=("middle","score") if what=="sim" else ("train-total","worker_score")
            result=next(r for r in p13.table(arm.upper()+"/vs-h81/"+table)
                        if r["layout"]==l and r["scope"]==scope)
            for suffix,record in (("h81",old),("candidate",new)):
                assert float(result['U_'+suffix])==fmt(record["total"])[-1]
            inc={key:fmt(d)[-1] for key,d in diff.items()}
            change=inc["total"]
            assert change==inc["L"]+inc["F"]+inc["eliminate"]+inc["rest"]
            visit,elim=diff["visit"],diff["eliminate"]
            row=[what,l,diff["L"]["Ir"],diff["F"]["Ir"],visit["stack"],visit["Bcm"],sites[-1][-1],
                 inc["L"],inc["F"],inc["visit"],elim["Ir"],elim["stack"],p56.components(elim)[2],
                 inc["eliminate"],inc["rest"],change,change-inc["eliminate"],
                 inc.get("nodes",inc["visit"])]
            print(*row)
            summary.append(row)
    save(out/"sites.tsv","arm layout trace L back after_L after_F L_size F_size marker Bcm".split(),sites)
    save(out/"loops.tsv","trace layout scope case".split()+EVENTS+"stack_self issue branches data I1 U".split(),rows)
    save(out/"attribution.tsv",("trace layout L_Ir F_Ir stack_visit Bcm_visit Bcm_marker L F visit "+
         "elim_Ir elim_stack elim_data elim rest total no_elim only_builder").split(),summary)


if __name__=="__main__":
    main(Path(sys.argv[1]),sys.argv[2],Path(sys.argv[3]))
