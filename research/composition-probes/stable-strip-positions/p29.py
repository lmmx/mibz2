"""P29. Attribute growth and unchanged bulk operations on the single D04 read."""
from collections import Counter
from pathlib import Path
import sys

from p4 import asm
from p23 import one
from prices import tsv
from profile import save
from score import EVENTS,ratios


def inspect(work,l):
    stem=work/("d04-sim-"+l)
    code={fn:asm(stem.with_suffix(".asm"),"::"+fn)
          for fn in ("construct_ranks","ordered_reduce")}
    data=Path(str(stem)+"-wiki-217.cg").read_text().splitlines()
    fn=None
    for i,line in enumerate(data):
        if line.startswith("fn="):
            fn=line.split("::")[-1]
        if fn not in code or not line.startswith("cfn="):
            continue
        assert data[i+1].startswith("calls=")
        n=int(data[i+1].split()[0][6:])
        pc,src,*v=data[i+2].split()
        op,args=code[fn][int(pc,16)]
        assert op.startswith(("call","jmp"))
        d=Counter(dict(zip(EVENTS,map(int,v))))
        if line.startswith("cfn=<alloc::"):
            key="allocator"
        elif "<memset@" in args:
            key="zero"
            if n==117:
                assert d["Dw"]==4096*n
                key="dictionary_zero"
        elif "<memcpy@" in args:
            key="copy"
            if fn=="ordered_reduce":
                key="dictionary_copy"
            elif d["Dw"]>4000000:
                key="strip_copy"
        else:
            continue
        yield [l,fn,pc,key,n,ratios(d,d)[0],*[d[k] for k in EVENTS]]


def main(work,out):
    out.mkdir(parents=True,exist_ok=True)
    calls,rows=[],[]
    for l in "DJ":
        total=Counter()
        for row in inspect(work,l):
            calls.append(row)
            total[row[3]]+=row[5]
        assert set(total)==set("allocator zero dictionary_zero dictionary_copy strip_copy copy".split())
        scores={r["scope"]:r for r in tsv("D04/vs-q3/score") if r["layout"]==l}
        ce=scores["coordinates"]
        credit=sum(w*max(0,int(ce["delta_"+k]))
                   for k,w in dict(Ir=.25,Bcm=14,Bim=14,D1mr=1,D1mw=1,DLmr=4,DLmw=4,I1mr=8).items())
        def saving(scope):
            return float(scores[scope]["U_q3"])-float(scores[scope]["U_candidate"])
        gate=.0015*one("Q3/vs-w1/worker_score","U_candidate",layout=l,scope="train-total")
        for what,value in [("gross",sum(total.values())),("all_growth",total["zero"]+total["allocator"])]:
            grant=value+credit
            boundary=saving("bottom+seal+wire")+grant
            net=saving("middle")+grant
            margin=net-gate
            rows.append([l,what,value,credit,grant,boundary,net,round(gate,2),round(margin,2),
                         int(min(boundary,margin)>0)])
            print(*rows[-1])
    save(out/"calls.tsv","layout caller pc role calls U".split()+EVENTS,calls)
    save(out/"transfer.tsv","layout credit calls coordinates total boundary middle gate margin enough".split(),rows)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
