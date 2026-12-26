"""F10. Smallest allocator-hot paths in the additional Layout::assign pass."""
import argparse
from collections import deque
import json
import re

from codegen import functions
from lab import FLAGS, digest
from machine import find
from routes import cfg, summarize
from wire import ARMS, tree


def loops(code, start):
    # Classify slot inserts by the presence of the ordinal computation.
    # A LONG takes the existing suffix branch, without allocation or grow.
    steps, flow = cfg(code)
    seen=set()
    queue=deque([(start,False,())])
    best={}
    while queue:
        pc,marked,path=queue.popleft()
        if pc==start and path:
            if marked not in best:
                best[marked]=summarize(steps,path)
            continue
        if (pc,marked) in seen or len(path)>=130:
            continue
        seen.add((pc,marked))
        op=steps[pc]
        if op.startswith("call"):
            continue
        new = marked or bool(re.search(r"^shl [^,]+,0x9$",op))
        for nxt in flow.get(pc,()):
            queue.append((nxt,new,path+(pc,)))
    return best


def extract(exe):
    code = find(functions(exe),"sq_layout::Layout::assign")
    short = [pc for pc,op in code if re.search(r"^movzx [^,]+,BYTE PTR \[",op)]
    band = [pc for pc,op in code if re.search(r"^shr [^,]+,0x28$",op)]
    assert len(short)==len(band)==1, (short,band)
    results = loops(code,short[0])
    shifts = loops(code,band[0])
    assert set(results)=={False,True} and set(shifts)=={False}
    for v in results.values():
        assert any("mov WORD PTR [" in x for x in v["code"])
        assert any("XMMWORD PTR [" in x for x in v["code"])
    return dict(binary=digest(exe),short=results[True],suffix=results[False],band=shifts[False])


def collect(layouts,arms):
    return {k:{a:extract(tree(a,"code")/f"target-aot-{k}/release/sq_driver") for a in arms}
            for k in layouts}


if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--layout",choices=FLAGS,nargs="+",default=list(FLAGS))
    p.add_argument("--arm",choices=ARMS,nargs="+",default=list(ARMS))
    p.add_argument("--summary",action="store_true")
    args=p.parse_args()
    res=collect(args.layout,args.arm)
    if args.summary:
        for lay,row in res.items():
            for a,r in row.items():
                print(lay,a,*(r[k]["ops"] for k in ("short","suffix","band")))
    else:
        print(json.dumps(res,sort_keys=True,indent=1))
