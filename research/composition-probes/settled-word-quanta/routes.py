"""Extract recurring machine-code routes from objdump, with no timers."""
import argparse
from collections import deque
import json
import re

from codegen import functions
from grouped import NAMES, tree
from lab import FLAGS, HOME, digest
from machine import find
from stage import AOT, tree as old_tree


def cfg(stream):
    steps = dict(stream)
    flow = {}
    # A terminal branch can return to an earlier epilogue. Only
    # fallthrough needs another instruction inside this symbol.
    for i,(pc,op) in enumerate(stream):
        successors = []
        if op.startswith("j"):
            t = op.split()[1]
            if re.fullmatch("[0-9a-f]+",t) and int(t,16) in steps:
                successors.append(int(t,16))
        if i+1<len(stream) and not op.startswith(("jmp","ret","ud2","int3")):
            successors.append(stream[i+1][0])
        flow[pc]=successors
    return steps,flow


def word(op):
    return bool(re.search(r"^movzx [^,]+,WORD PTR \[",op))


def out(op,key):
    return bool(re.search(r"^v?mov\w+ "+key+r"MMWORD PTR \[(?!rsp)[^\]]+\],",op))


def clean(pc,op):
    # Retain call symbols and branch destinations, remove linker annotation
    # on jumps and the contents of possibly long mangled names.
    if "memcpy@" in op:
        op=op.split("#")[0].strip()+" memcpy"
    elif op.startswith("j") or " #" in op:
        op=op.split(" <")[0].split(" #")[0]
    return f"{pc:x} {op}"


def summarize(steps,path):
    calls=[clean(pc,steps[pc]) for pc in path if steps[pc].startswith("call")]
    return dict(ops=len(path),calls=calls,stack=sum("[rsp" in steps[i] for i in path),
                branches=sum(steps[i].startswith("j") for i in path),
                multiply=sum("pclmul" in steps[i] for i in path),
                code=[clean(i,steps[i]) for i in path])


def route(stream, target, start=None, allow_copy=False, first_word=True):
    """A shortest loop from one visitor to the next with the stated effects.

    Counts word reads, XMM writes, YMM writes, memcpy, ticket halfword
    writes and PCLMUL. A CFG path alone need not be feasible. Only use
    paths confirmed against source and the predicates in the assembly.
    """
    steps, flow = cfg(stream)
    if start is None and first_word:
        start = next(pc for pc,op in stream if word(op))
    assert start in steps
    zero = (0,)*len(target)
    todo = deque([(start,zero,())])
    seen = set()
    while todo:
        pc,total,path=todo.popleft()
        if pc==start and total==target and path:
            return summarize(steps,path)
        if (pc,total) in seen or len(path)>230:
            continue
        seen.add((pc,total))
        op=steps[pc]
        if op.startswith("call") and not (allow_copy and "memcpy@" in op):
            continue
        wt=bool(re.search(r"^mov WORD PTR \[(?!rsp)",op))
        changes=(word(op),out(op,"X"),out(op,"Y"),"memcpy@" in op,wt,"pclmul" in op)
        nxt=tuple(x+int(y) for x,y in zip(total,changes))
        if any(x>y for x,y in zip(nxt,target)):
            continue
        for q in flow.get(pc,()):
            todo.append((q,nxt,path+(pc,)))
    return None


def crc_cycles(c):
    # One stock step and one jump each use eight products. Identify each
    # distinct loop by the set of addresses of its multiply instructions.
    seen={}
    for pc,op in c:
        if "pclmul" not in op:
            continue
        v=route(c,(0,0,0,0,0,8),pc,first_word=False)
        if v is None:
            # A jump reads code and length from the action, as two u16s
            # or a u32 and a u16 depending on LLVM's load selection.
            for nw in (1,2,3):
                v=route(c,(nw,0,0,0,0,8),pc,first_word=False)
                if v is not None:
                    break
        if v is not None:
            key=tuple(sorted(x.split()[0] for x in v["code"] if "pclmul" in x))
            if key not in seen:
                seen[key]=v
    return sorted(seen.values(),key=lambda v:v["ops"])


def archive(exe, arm):
    syms=functions(exe)
    control=arm=="control"
    s="spell_inline_long_avx2" if control else "settled::group::page"
    f=find(syms,s)
    c=find(syms,"crc::update_with" if control else "settled::fold::four")
    if control:
        paths=dict(short=route(f,(1,1,0,0,0,0)),
                   to64=route(f,(1,4,0,0,0,0)),
                   to127=route(f,(1,0,4,0,0,0)),
                   to191=route(f,(1,0,6,0,0,0)))
    else:
        paths=dict(short=route(f,(8,8,0,0,0,0)),
                   to128=route(f,(1,0,4,0,0,0)),
                   more_copy=route(f,(1,0,4,1,2,0),allow_copy=True),
                   more_inline=route(f,(1,0,6,0,2,0)))
    calls=[clean(pc,op) for pc,op in f if op.startswith("call")]
    crc=crc_cycles(c)
    if not all(paths[k] for k in (["short","to64","to127","to191"] if control else ["short","to128"])):
        raise ValueError((s, [(k,not not v) for k,v in paths.items()]))
    assert crc
    return dict(binary=digest(exe), spelling=s, paths=paths, page_calls=calls, crc=crc)


def collect(layouts, arms):
    out = {}
    data=[json.loads(x) for name in ("aot-code.out","f7-code.out","f7-code-fix.out")
          if (HOME/name).exists() for x in (HOME/name).read_text().splitlines() if x]
    for layout in layouts:
        out[layout]={}
        for arm in arms:
            root=(old_tree if arm=="control" else tree)(arm,"code")
            exe=root/f"target-aot-{layout}/release/sq_driver"
            v=archive(exe,arm)
            b,=[x for x in data if x["src"]==root.name and x["layout"]==layout]
            assert b["binary"]==v["binary"] and b["flags"]==(FLAGS[layout]+" "+AOT).strip()
            assert not b["observe"]
            out[layout][arm]=v
    assert len({(x["rustc"],x["lock"]) for x in data})==1
    return out


if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--layout",nargs="+",choices=FLAGS,default=list(FLAGS))
    p.add_argument("--arm",nargs="+",choices=["control",*NAMES],default=["control",*NAMES])
    p.add_argument("--summary",action="store_true")
    args=p.parse_args()
    d=collect(args.layout,args.arm)
    if args.summary:
        for layout,arms in d.items():
            for arm,m in arms.items():
                print(layout,arm, {k:(r["ops"],r["stack"]) if r else None
                                   for k,r in m["paths"].items()},
                      [r["ops"] for r in m["crc"]])
    else:
        print(json.dumps(d,indent=2,sort_keys=True))
