"""Q3 attribution on the original P11 and Callgrind traces, no candidate."""
from collections import Counter, defaultdict
from pathlib import Path
import sys

import p4,p11,p13,p14,p17
from profile import sha,save
from score import EVENTS

SLOW="::wire_fwd_slow::<1008, 1024>"
REFILL="::cursor_refill::<1008, 1024>"
LIVE={"wire":p14.WIRE,"slow":SLOW,"refill":REFILL}


def sizes(work):
    out=Counter()
    trace=work/"p11.trace"
    assert sha(trace.read_bytes())==p13.table("P11/inputs")[0]["trace_sha256"]
    with trace.open("rb") as f:
        source=p11.Reader(f)
        for row in p13.by_block("P3").values():
            b=p11.Block(source,row)
            for spans,ph in zip(b.ranges,b.chunks):
                cuts=[x for x,y in ph[1:]]
                i=0
                for lo,hi in spans:
                    prev=i
                    while i<len(cuts) and cuts[i]<hi:
                        assert lo<=cuts[i]
                        i+=1
                    if i==prev:
                        mode="fast"
                    else:
                        mode="slow"
                    bounds=sorted(set([lo,hi]+cuts[prev:i]))
                    for a,z in zip(bounds,bounds[1:]):
                        assert z>a
                        out[mode,z-a]+=1
                assert i==len(cuts)
        assert not f.read(1)
    slow={w:n for (kind,w),n in out.items() if kind=="slow"}
    fast={w:n for (kind,w),n in out.items() if kind=="fast"}
    assert sum(fast.values())==398488-17976
    assert sum(slow.values())==34961
    assert sum(w*n for w,n in slow.items())==3880344
    assert sum(n for w,n in slow.items() if w>=8)==27142
    assert sum(n for w,n in slow.items() if 4<=w<8)==3620
    assert sum(n*((w-1)//8) for w,n in slow.items() if w>=8)==466359
    assert sum(n*((w-1)//32) for w,n in fast.items() if w>16)==158197
    assert sum(n for w,n in fast.items() if w>16 and (w-1)&16)==101858
    print("Slow rows ≥32",sum(w*n for w,n in slow.items() if w>=32))
    return [[w,fast.get(w,0),slow.get(w,0)] for w in sorted(fast.keys()|slow.keys())]


def part(key,n):
    # Zero-based disassembly index in D, before excluding unexecuted
    # PCs and alignment nops. Padding charged to entry, never to iterations.
    if key=="refill":
        return "refill"
    if key=="slow":
        if 60<=n<=70: return "slow-wide-loop"
        if n<21 or n>=138: return "slow-frame"
        if 31<=n<=50: return "split"
        if 108<=n<=137: return "reload"
        return "slow-tail"
    if n<125 or n>=328: return "outer"
    if 143<=n<=147: return "loop"
    if 148<=n<=155 or n in (158,159): return "read"
    if n in (156,157): return "code"
    if 160<=n<=166: return "cursor"
    if 294<=n<=326: return "spill"
    if 205<=n<=219: return "avx-wide-loop"
    if 195<=n<=204 or 220<=n<=223 or n in (169,170): return "avx-choice"
    if 125<=n<=142: return "avx-mask-pair"
    return "avx-rest"


def align(d,dlive,code,hits,fn):
    # Compare instruction *and frequency* without branch/call offsets
    # and constants loaded PC-relative. No accounting based on symbols
    # other than the three listed here.
    reference=[]
    def token(op,args):
        return (op,"" if op.startswith(("j","call")) or "%rip" in args else args)
    def nop(op):
        return op.startswith("nop") or op=="data16"
    if d=="D":
        for i,(pc,(op,args)) in enumerate(code.items()):
            if hits[pc]["Ir"] and not nop(op):
                reference.append((i,token(op,args),hits[pc]["Ir"]))
        dlive[fn]=reference
    it=iter(dlive[fn])
    group=next(it)
    for pc,(op,args) in code.items():
        n=hits[pc]["Ir"]
        if not n: continue
        ix,sig,expected=group
        if not nop(op):
            assert (token(op,args),n)==(sig,expected),(pc,n,group)
            group=next(it,None)
        yield ix,pc
    assert group is None


def audit(work,d,dlive):
    trace=work/f"q3-sim-{d}-wiki-217.cg"
    assert sha(trace.read_bytes())==next(r["simulation_sha256"] for r in p13.table("Q3/inputs")
                                         if r["layout"]==d)
    ref={r["arc"]:Counter({k:int(r[k]) for k in EVENTS}) for r in p13.table("Q3/arcs")
         if r["layout"]==d}
    geometry={k:int(v) for k,v in p13.table("P14/lanes")[-1].items() if k!="block"}
    parts=defaultdict(Counter)
    sites=[]
    arc=ref["wire-plain"]
    for key,fn in LIVE.items():
        listing=work/f"q3-sim-{d}.asm"
        code=p4.asm(listing,fn)
        text=list(p17.relative_text(code))
        assert text==list(p17.relative_text(p4.asm(work/f"w1-sim-{d}.asm",fn)))
        hits,children,callee=p14.read(trace,fn)
        if key=="wire":
            p14.separate(hits,code,geometry,[],d)
        child=Counter()
        total=Counter()
        for ix,pc in align(d,dlive,code,hits,key):
            op,args=code[pc]
            # The alignment nops at the loop *entry* are paid once per
            # initial jump into the loop, not at every iteration.
            pre=(key,ix) in (("wire",205),("slow",60)) and (op.startswith("nop") or op=="data16")
            p=part(key,ix-1 if pre else ix)
            v=hits[pc]
            if pc in callee:
                expected,n={"wire":(SLOW,17976),"slow":(REFILL,20466)}[key]
                assert callee[pc].endswith(expected) and v["Ir"]==n
                child.update(children[pc])
                total.update(children[pc])
            total.update(v)
            parts[p].update(v)
            if v["Bcm"] or pc in callee or ix in (60,205):
                sites.append([d,key,p,hex(pc),ix,op,args.partition(" <")[0],v["Ir"],v["Bcm"]])
        assert arc==total,(key,arc-total,total-arc)
        arc=child
    assert not arc
    parts["dispatch"]=ref["wire"]-ref["wire-plain"]
    assert sum(parts.values(),Counter())==ref["wire"]
    assert parts["slow-wide-loop"]["Ir"]==466359*11
    assert parts["avx-wide-loop"]["Ir"]==158197*15
    rows=[]
    for p,v in sorted(parts.items()):
        u=p14.units(v)
        rows.append([d,p,*[v[k] for k in EVENTS],f'{u:.2f}',f'{v["Ir"]/4:.2f}',
                     f'{u-v["Ir"]/4:.2f}',f'{u/p14.units(ref["wire"]):.8f}'])
    def u(*names):
        return sum(p14.units(parts[p]) for p in names)
    slow=u("slow-frame","reload","split","refill","slow-wide-loop","slow-tail")
    fast=p14.units(ref["wire-plain"])-slow-u("spill")
    print(d,"U slow, refill, control, fill, 8-wide",slow,u("refill"),
          slow-u("slow-wide-loop","slow-tail"),u("slow-wide-loop","slow-tail"),u("slow-wide-loop")/466359)
    print(d,"U fast, all AVX, 32-wide",fast,u(*[p for p in parts if p.startswith("avx")]),
          u("avx-wide-loop")/158197)
    return rows,sites


def main(work,out):
    widths=sizes(work)
    rows,sites,dlive=[],[],{}
    for d in "DJ":
        data,check=audit(work,d,dlive)
        rows.extend(data)
        sites.extend(check)
    out.mkdir(parents=True,exist_ok=False)
    save(out/"counts.tsv",["width","fast","slow"],widths)
    save(out/"budget.tsv",["layout","region",*EVENTS,"U","issue","miss","share"],rows)
    save(out/"sites.tsv","layout body region pc indexD op operands Ir Bcm".split(),sites)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
