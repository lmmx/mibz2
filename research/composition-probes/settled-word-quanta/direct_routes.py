"""F13. Unobserved release cycles with matching flags and identical lockfiles."""
import argparse
from collections import deque
import json
import re

from codegen import functions
from direct import ARMS,tree
from lab import FLAGS,HOME,RUST,digest
from machine import lines
from routes import archive as control,cfg,clean,summarize
from stage import AOT
from wire_routes import archive


def products(code):
    # A complete iteration has an even number of products (both
    # halves of each weighted vector). The singleton compaction cannot
    # participate. Do not accidentally take cold error paths or calls.
    ops,flow=cfg(code)
    found={}
    for head,ins in code:
        if "pclmul" not in ins:
            continue
        q=deque([(head,())])
        seen=set()
        while q:
            pc,path=q.popleft()
            if pc==head and path:
                inst=summarize(ops,path)
                mul=inst["multiply"]
                if mul%2==0 and mul:
                    key=tuple(sorted(i for i in path if "pclmul" in ops[i]))
                    if key not in found:
                        inst["shuffles"]=sum("pshufb" in ops[i] for i in path)
                        inst["compares"]=sum("pcmpeqb" in ops[i] for i in path)
                        inst["movemasks"]=sum("pmovmskb" in ops[i] for i in path)
                        inst["per_vector"]=inst["ops"]/(mul//2)
                        found[key]=inst
                break
            if pc in seen or len(path)>180:
                continue
            seen.add(pc)
            if not ops[pc].startswith("call"):
                q.extend((nxt,path+(pc,)) for nxt in flow.get(pc,()))
    return list(found.values())


def seed_loops(exe):
    loops=[]
    for name,(_,body) in functions(exe).items():
        if "sq_moment::compute" in name:
            v=products(lines(body))
            assert v,name
            loops.extend(v)
    assert loops
    return loops


def inspect(arms,layouts):
    builds=[json.loads(s) for k in ("ctrl","code") for s in (HOME/("f13-"+k+".out")).read_text().splitlines()]
    assert len(set(v["lock"] for v in builds))==1
    results={}
    for layout in layouts:
        results[layout]={}
        for arm in ("control",*arms):
            root=tree(arm,"code")
            exe=root/f"target-aot-{layout}/release/sq_driver"
            row,=[r for r in builds if r["src"]==root.name and r["layout"]==layout]
            assert row["flags"]==(FLAGS[layout]+" "+AOT).strip()
            assert not row["observe"] and row["rustc"]==RUST
            val=(control if arm=="control" else archive)(exe,arm)
            assert row["binary"]==val["binary"]
            if arm!="control":
                val["seeds"]=seed_loops(exe)
            results[layout][arm]=val
    return results


if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--arm",nargs="+",choices=ARMS,default=ARMS)
    p.add_argument("--layout",nargs="+",choices=FLAGS,default=list(FLAGS))
    p.add_argument("--summary",action="store_true")
    opts=p.parse_args()
    items=inspect(opts.arm,opts.layout)
    if opts.summary:
        for layout,values in items.items():
            for arm,record in values.items():
                print(layout,arm,{k:(s["ops"],s["stack"]) if s else None for k,s in record["paths"].items()},
                      [s["ops"] for s in record["crc"]],
                      [(s["per_vector"],s["compares"]) for s in record.get("seeds",[])])
    else:
        print(json.dumps(items,indent=1,sort_keys=True))
