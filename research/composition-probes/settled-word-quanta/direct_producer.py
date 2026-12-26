"""F13. Price the real narrow seal cycle with metadata, fresh words and forward progress."""
import argparse
from collections import deque
import json
import re
from direct import ARMS,tree
from lab import FLAGS,digest,read
from machine import lines
from routes import cfg,summarize

# Semantic constraints rather than matching registers or addresses.
MASS,NODE,SHORT,CURSOR,SUFFIX,SWAR,COPY,HASH,FLAG,JOIN,PACK,SAVED=(1<<i for i in range(12))


def narrow(exe):
    names=read("objdump","-tC",exe)
    hits=[s for s in names.splitlines() if "::induced_out_scratch_flat_with::" in s and "::Narrow" in s]
    hit,=hits
    parts=hit.split()
    start=int(parts[0],16)
    end=start+int(parts[4],16)
    return lines(read("objdump","-dC","--no-show-raw-insn","-Mintel",
                      f"--start-address={start}",f"--stop-address={end}",exe))


def tags(code):
    out={}
    for i,(pc,op) in enumerate(code):
        mask=0
        if op.startswith("imul ") and any("add QWORD PTR" in a for _,a in code[i+1:i+4]):
            mask|=MASS
        if re.match(r"shr [^,]+,0x10$",op):
            mask|=NODE
        if re.match(r"mov BYTE PTR \[rsp\+[^]]*\*",op):
            mask|=SHORT
        if re.match(r"shl [^,]+,0x9$",op):
            mask|=CURSOR
        if re.match(r"cmp BYTE PTR \[rsp\+[^]]*\*",op):
            mask|=SUFFIX
        if op.startswith("sbb "):
            mask|=SWAR
        if "memcpy@" in op and op.startswith("call"):
            mask|=COPY
        if "0xbf58476d1ce4e5b9" in op:
            mask|=HASH
        if "scan_long_word_flags" in op and op.startswith("call"):
            mask|=FLAG
        if "sq_moment::compute" in op and op.startswith("call"):
            mask|=JOIN
        if re.match(r"and [^,]+,0x7$",op):
            mask|=PACK
        if re.match(r"cmp [^,]+,0x10000$",op):
            mask|=SAVED
        out[pc]=mask
    return out


def loop(code,mask,need):
    start,=[pc for pc,op in code if re.match(r"shl [^,]+,0x28$",op)]
    ins,flow=cfg(code)
    q=deque([(start,0,())])
    seen=set()
    while q:
        pc,v,path=q.popleft()
        if pc==start and path:
            if v==need:
                return summarize(ins,path)
            continue
        if (pc,v) in seen or len(path)>300:
            continue
        seen.add((pc,v))
        op=ins[pc]
        if op.startswith("call") and not mask[pc]&(COPY|JOIN|FLAG):
            continue
        n=v|mask[pc]
        if n & ~need:
            continue
        for nxt in flow.get(pc,()):
            q.append((nxt,n,path+(pc,)))
    raise ValueError((hex(start),hex(need),[hex(i) for i,m in mask.items() if m&need][:30]))


def inspect(exe,arm):
    code=narrow(exe)
    mask=tags(code)
    common=MASS|NODE
    short=common|SHORT|SUFFIX|(CURSOR if arm!="control" else 0)
    long=common|HASH|COPY|PACK|SAVED
    kinds={"literal":common,"short":short,"swar":short|SWAR,"long":long|FLAG}
    if arm!="control" and arm[1]=="I":
        kinds["selected"]=long|JOIN
    paths={k:loop(code,mask,w) for k,w in kinds.items()}
    for k in ("short","swar"):
        writes=sum(bool(re.search(r"v?mov\w+ XMMWORD PTR \[(?!rsp)",x))
                   for x in paths[k]["code"])
        assert writes==(1 if arm=="control" else 2),(arm,k,writes)
    return dict(binary=digest(exe),paths=paths)


if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--arm",nargs="+",choices=ARMS,default=ARMS)
    p.add_argument("--layout",nargs="+",choices=FLAGS,default=list(FLAGS))
    p.add_argument("--summary",action="store_true")
    a=p.parse_args()
    results={}
    for layout in a.layout:
        results[layout]={}
        for arm in ("control",*a.arm):
            exe=tree(arm,"code")/f"target-aot-{layout}/release/sq_driver"
            record=inspect(exe,arm)
            if a.summary:
                print(layout,arm,{k:(v["ops"],v["stack"]) for k,v in record["paths"].items()})
            results[layout][arm]=record
    if not a.summary:
        print(json.dumps(results,sort_keys=True,indent=1))
