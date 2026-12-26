"""P23. Is there enough speculation in L14 to justify the conditional arm?"""
from collections import Counter
import sys
from pathlib import Path

import p4,p6
from prices import tsv
from profile import save

# Boundaries of issued G and I instruction groups in the saved profiles.
# End excluded. Neither range includes a conditional move.
PC={"D":(0x88920,0x88990,0x88a02,0x88a49),"J":(0x8bb70,0x8bbe7,0x8bc59,0x8bca0)}


def one(path,field,**where):
    r,=[r for r in tsv(path) if all(r[k]==x for k,x in where.items())]
    return float(r[field])


def main(work,out):
    out.mkdir(parents=True,exist_ok=True)
    p6.FN="::local_nodes"
    ch=tsv("P21/chains")[-1]
    s=int(ch["strips"])
    assert s==375526
    zero_g=s-int(ch["both"])-int(ch["G"])
    zero_i=s-int(ch["both"])-int(ch["I"])
    assert (zero_g,zero_i)==(110419,130827)
    tariff=0
    for k in ("stock_G","stock_I"):
        tariff+=min(one("P21/branches","actual_"+l,predicate=k) for l in "DJ")
    assert tariff==99694+123408
    rows=[]
    for l in "DJ":
        stem=work/("l14-sim-"+l)
        code=p4.asm(stem.with_suffix(".asm"),p6.FN)
        g,h,i,j=PC[l]
        tot=Counter()
        direct=Counter()
        for pc,arc,v in p6.observe(Path(str(stem)+"-wiki-217.cg")):
            tot.update(v)
            if arc:
                continue
            op,args=code[pc]
            if p4.category(op,args)=="stack_operand":
                continue
            if op.startswith(("cmov","set")):
                direct["select"]+=v["Ir"]
            elif g<=pc<h:
                direct["G"]+=v["Ir"]
            elif i<=pc<j:
                direct["I"]+=v["Ir"]
        assert tot["Ir"]==one("L14/parts","Ir",layout=l,stage="nodes")
        assert all(direct[k]%s==0 for k in ("G","I"))
        a,b=(direct[k]//s for k in ("G","I"))
        stack=one("L14/classes","delta",layout=l,fn="nodes",**{"class":"stack_operand"})
        credit=(a*zero_g+b*zero_i+direct["select"]+4*s)/4
        cost=2*s/4+14*tariff
        def diff(scope):
            return (one("L14/vs-q3/score","U_candidate",layout=l,scope=scope)
                    -one("L14/vs-q3/score","U_q3",layout=l,scope=scope))
        gate=.0015*one("Q3/vs-w1/worker_score","U_candidate",layout=l,scope="train-total")
        for give in (0,.5,1):
            net=credit-cost+give*stack/4
            seal=net-diff("through-seal")
            middle=net-diff("middle")
            margin=middle-gate
            accept=seal>0 and margin>0
            rows.append([l,a,b,direct["select"],4*s,int(stack),give,credit,cost,net,
                         round(seal,2),round(middle,2),round(gate,2),round(margin,2),int(accept)])
            print(*rows[-1])
    save(out/"potential.tsv",
         "layout G_ops I_ops selectors extra stack fraction credit cost net seal middle threshold margin viable".split(),rows)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
