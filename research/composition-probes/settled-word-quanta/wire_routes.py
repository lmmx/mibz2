"""F10. Static audit of the executable without the live counter observer."""
import argparse
from collections import deque
import json
import re

from codegen import functions
from lab import FLAGS, HERE, HOME, RUST, digest
from machine import find
from routes import cfg, clean, crc_cycles, out, summarize, word
from stage import AOT
from wire import ARMS, tree


def paths(f):
    # Count from the first u16 fetch to its next execution. Do not
    # constrain u16 reloads of stacked values or header lengths.
    steps, links = cfg(f)
    start = next(pc for pc,op in f if word(op) and "[rsp" not in op)
    queue = deque([(start,(0,0,0,0),())])
    seen = set()
    found = {}
    while queue:
        pc,t,path = queue.popleft()
        if pc==start and path:
            if t not in found:
                found[t]=summarize(steps,path)
            continue
        if (pc,t) in seen or len(path)>250:
            continue
        seen.add((pc,t))
        op=steps[pc]
        call=op.startswith("call")
        if call and "memcpy@" not in op:
            continue
        action = bool(re.search(r"^mov WORD PTR \[(?!rsp)",op))
        change=(out(op,"X"),out(op,"Y"),action,call)
        v=tuple(x+int(y) for x,y in zip(t,change))
        if any(a>b for a,b in zip(v,(8,12,2,1))):
            continue
        for nxt in links.get(pc,()):
            queue.append((nxt,v,path+(pc,)))
    return found


def archive(exe,arm):
    syms=functions(exe)
    spelling="settled::group::page"
    f=find(syms,spelling)
    c=find(syms,"settled::fold::vector_fold::four")
    paths_by_effect=paths(f)
    requested = dict(short=(8,0,0,0), small=(0,4,0,0), clip=(0,4,2,1))
    requested.update({f"more{k}":(0,4+k*2,2,0) for k in range(1,5)})
    raw={key:paths_by_effect.get(effect) for key,effect in requested.items()}
    if not raw["short"] or not raw["small"]:
        raise ValueError((arm,list(paths_by_effect.keys())))
    # The "clip" route must correspond to the last reservation only.
    # Verify the exact range predicate manually before treating it as cold.
    calls=[clean(pc,op) for pc,op in f if op.startswith("call")]
    crcs=crc_cycles(c)
    for r in crcs:
        r["shuffles"]=sum("pshufb" in i for i in r["code"])
        r["swaps"]=sum("bswap" in i for i in r["code"])
    return dict(binary=digest(exe),paths=raw,page_calls=calls,crc=crcs,
                spelling=spelling)


def collect(layouts,arms):
    control=HERE/"results/f4/arms.jsonl"
    builds=[json.loads(line) for path in (control,HOME/"f10-code.out")
            for line in path.read_text().splitlines() if line]
    assert all(a["rustc"]==RUST and not a["observe"] for a in builds)
    assert len({a["lock"] for a in builds})==1
    out={}
    for layout in layouts:
        out[layout]={}
        for arm in arms:
            root=tree(arm,"code")
            exe=root/f"target-aot-{layout}/release/sq_driver"
            entry,=[b for b in builds if b["src"]==root.name and b["layout"]==layout]
            assert entry["flags"]==(FLAGS[layout]+" "+AOT).strip()
            v=archive(exe,arm)
            assert v["binary"]==entry["binary"]
            out[layout][arm]=v
    return out


if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--layout",nargs="+",choices=FLAGS,default=list(FLAGS))
    p.add_argument("--arm",nargs="+",choices=ARMS,default=list(ARMS))
    p.add_argument("--summary",action="store_true")
    args=p.parse_args()
    results=collect(args.layout,args.arm)
    if args.summary:
        for lay,a in results.items():
            for arm,v in a.items():
                print(lay,arm, {k:(r["ops"],r["stack"]) if r else None for k,r in v["paths"].items()},
                      [(r["ops"],r["shuffles"],r["swaps"]) for r in v["crc"]])
    else:
        print(json.dumps(results,sort_keys=True,indent=1))
