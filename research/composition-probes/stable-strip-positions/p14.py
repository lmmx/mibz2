"""P14. Partition the frozen W1 direct training arcs. No decoder changes."""
from collections import Counter, defaultdict
import csv
from pathlib import Path
import sys

from p4 import asm
from profile import LABEL, save, sha
from score import EVENTS, ratios

ROOT=Path(__file__).resolve().parent
BANDS=398488
EDIT="::edited_length::<true>"
WIRE="::wire_fwd_edges_plain_avx2::<1008, 1024>"
# Half-open PC ranges for the exact SHA-checked W1 builds.
# Stack J2 zero and query setup, byte loop, first J2, J3, band search, suffix, interior.
EDIT_PCS={
    "D":(0xab7d8,0xab880,0xab8ce,0xabb3e,0xabdbe,0xabf22,0xac1c0),
    "J":(0xafa49,0xafaf0,0xafb49,0xafdbe,0xb00c7,0xb0245,0xb0510),
}
PROBES={
    "D":(0xab909,0xaba1d,0xabb6c,0xabcad),
    "J":(0xafb8b,0xafc9d,0xafdec,0xaff7d),
}
# Band length/capacity, unrelated reg move, pack+append after k+=width, in_node update.
PACK={
    "D":(0x7c29c,0x7c2b0,0x7c2b6,0x7c2db),
    "J":(0x7ec65,0x7ec79,0x7ec7f,0x7eca4),
}
# Advance pointer, previous k, bits load + required code shift, destination bits, span use.
READ={
    "D":(0x4241a,0x4242f,0x4244b,0x42452,0x4245c),
    "J":(0x42fea,0x42fff,0x4301b,0x43022,0x4302c),
}


def tbl(name):
    with (ROOT/"results"/"W1"/(name+".tsv")).open() as f:
        return list(csv.DictReader(f,delimiter="\t"))


def units(v):
    return ratios(v,v)[0]


def read(path,suffix):
    costs,calls=defaultdict(Counter),defaultdict(Counter)
    callee={}
    here=arc=False
    for line in path.read_text().splitlines():
        if line.startswith("events: "):
            assert line.split()[1:]==EVENTS
        elif line.startswith("fn="):
            here=line.endswith(suffix)
        elif here and line.startswith("cfn="):
            name=line[4:]
        elif here and line.startswith("calls="):
            arc=True
        elif here and line.startswith("0x"):
            row=line.split()
            pc=int(row[0],16)
            if arc:
                assert callee.setdefault(pc,name)==name
            (calls if arc else costs)[pc].update(dict(zip(EVENTS,map(int,row[2:]))))
            arc=False
    assert not arc
    return costs,calls,callee


def lanes(work):
    # Independent geometry, without the profiler. Within an epoch that
    # had no cut at end of input, cursor_init/refill offers all C entries
    # remaining in the chunk, including an unused end on the final chunk.
    from p11 import Block, Reader
    from p13 import by_block, table
    from bisect import bisect_left
    high=0
    trace=work/"p11.trace"
    assert sha(trace.read_bytes())==table("P11/inputs")[0]["trace_sha256"]
    c=Counter()
    rows=[]
    with trace.open("rb") as f:
        src=Reader(f)
        for i,r in by_block("P3").items():
            b=Block(src,r)
            high=max(high,b.m)  # all normal sizes = m, P13
            v=Counter()
            for a,(q,spans) in enumerate(zip(b.queues,b.ranges)):
                if not q:
                    continue
                end=0
                for j,(lo,hi) in enumerate(spans):
                    span=hi-lo
                    dst=b.bands[b.start[a]+j][1]
                    def limit(t):
                        k=(t//1008+1)*1008
                        next_epoch=((q[t]>>16)+1)<<16
                        return min(k,bisect_left(q,next_epoch)) if next_epoch<=b.m else k
                    if not j:
                        end=limit(0)
                    if hi>end:
                        v["slow"]+=1
                        end=limit(hi-1)
                    elif span>16:
                        v["wide"]+=1
                    elif end-lo>=16 and dst+16<=high:
                        v["pair"]+=1
                        v["first"]+=min(span,8)
                        v["second"]+=max(0,span-8)
                    elif span>=8:
                        v["mid"]+=1
                    elif end-lo>=8 and dst+8<=high:
                        v["single"]+=1
                        v["last"]+=span
                    else:
                        v["tiny"]+=1
                    assert end>=hi
            rows.append((i,v))
            c.update(v)
        assert not f.read(1)
    print("geometry",c)
    assert [c[k] for k in ("pair","first","second","single","last","slow")]==[
        227679,1060727,310722,1991,6091,17976]
    assert sum(c[n] for n in ("slow","wide","pair","mid","single","tiny"))==BANDS
    return rows+[("total",c)]


def separate(hits,code,geometry,sites,d):
    pcs=list(code)
    masks=[i for i,pc in enumerate(pcs) if code[pc][0]=="vpmaskmovd"]
    assert len(masks)==3 and masks[1]==masks[0]+1
    for i,n,t in zip(masks,("pair","pair","single"),("first","second","last")):
        store,pc=pcs[i],pcs[i+1]
        assert hits[store]["Ir"]==geometry[n]
        want=BANDS if t=="second" else geometry[n]
        v=hits[pc]
        assert v["Ir"]==want+geometry[t]
        sites.append([d,"wire","store-"+t,hex(store),*code[store],geometry[n]])
        for col,dest,x in (("Ir","Dw",geometry[t]),("I1mr","D1mw",v["I1mr"]),
                           ("ILmr","DLmw",v["ILmr"])):
            v[col]-=x
            hits[store][dest]+=x


def audit(work,d,geometry):
    ref={r["stage"]:Counter({k:int(r[k]) for k in EVENTS})
         for r in tbl("parts") if r["layout"]==d}
    leaf={r["arc"]:Counter({k:int(r[k]) for k in EVENTS})
          for r in tbl("arcs") if r["layout"]==d}
    stem="w1-sim-"+d
    trace=work/(stem+"-wiki-217.cg")
    assert sha(trace.read_bytes())==next(r["simulation_sha256"] for r in tbl("inputs")
                                         if r["layout"]==d)
    rows,sites=[],[]
    counts=defaultdict(Counter)
    for stage,fn in (("edit",EDIT),("seal",LABEL["reduce"]),("wire",WIRE)):
        code=asm(work/(stem+".asm"),fn)
        hits,children,who=read(trace,fn)
        if stage=="wire":
            separate(hits,code,geometry,sites,d)
            extra=ref[stage].copy()
            extra.subtract(leaf["wire-plain"])
            assert min(extra.values())>=0
            counts[stage,"dispatch"].update(extra)
        if stage=="edit":
            for pc,n in zip(PROBES[d],(76312,59283,23770,16405)):
                assert hits[pc]["Ir"]==n and code[pc][0]=="mov" and ",4)" in code[pc][1]
                sites.append([d,stage,"probe",hex(pc),*code[pc],n])
        for pc,v in sorted(hits.items()):
            name=who.get(pc,"")
            child=children[pc]
            op,args=code[pc]
            if stage=="edit":
                x,q,j,k,a,b,i=EDIT_PCS[d]
                part=("rest" if pc<x or pc>=i else "setup" if pc<q else "queue" if pc<j
                      else "j2" if pc<k else "j3" if pc<a else "bands" if pc<b else "suffix")
                if name.endswith("::emit_band_range_hits"):
                    assert part in ("bands","suffix")
                    counts[stage,part+"-emit"].update(child)
                    sites.append([d,stage,part+"-emit",hex(pc),op,name,v["Ir"]])
                    child=Counter()
            elif stage=="seal":
                if any(name.endswith(LABEL[f]) for f in ("nodes","eliminate","bottom")):
                    child=Counter()
                a,b,c,e=PACK[d]
                part="append" if a<=pc<b or c<=pc<e else "kept"
            else:
                inc,k,load,dst,end=READ[d]
                if pc==inc:
                    assert op=="add" and args.startswith("$0x8,%r15") and v["Ir"]==BANDS
                    part="loop"
                elif inc<pc<k:
                    part="loop"
                elif k<=pc<load or dst<=pc<end:
                    part="read"
                elif name.endswith("::wire_fwd_slow::<1008, 1024>"):
                    assert v["Ir"]==17976
                    part="slow-call"
                elif "%ymm" in args or op.startswith("vpmaskmov"):
                    part="wide-fill"
                else:
                    part="kept"
            if part in ("append","read","loop","slow-call"):
                sites.append([d,stage,part,hex(pc),op,args.partition(" <")[0],v["Ir"]])
                if part!="slow-call":
                    assert v["Ir"]==BANDS and not child
            counts[stage,part].update(v)
            counts[stage,part].update(child)
        total=Counter()
        for (s,p),v in counts.items():
            if s==stage:
                total.update(v)
                rows.append([d,s,p,*[v[k] for k in EVENTS],f"{units(v):.2f}",
                             f"{units(v)/units(ref[s]):.8f}"])
        assert total==ref[stage],(d,stage,total,ref[stage])
    for stage,part,n in [("seal","append",12),("wire","read",10),("wire","loop",5)]:
        assert counts[stage,part]["Ir"]==n*BANDS
    probes=counts["edit","j2"]+counts["edit","j3"]
    query=ref["edit"]-counts["edit","rest"]
    band=counts["seal","append"]+counts["wire","read"]
    print(d,"search and query shares",*(round(units(v)/units(ref["edit"]),5)
                                       for v in (probes,query)))
    print(d,"Band U per",*(round(units(v)/BANDS,5) for v in (band,band+counts["wire","loop"])))
    return rows,sites


def main(work,out):
    rows,sites=[],[]
    geom=lanes(work)
    for d in "DJ":
        a,b=audit(work,d,geom[-1][1])
        rows.extend(a)
        sites.extend(b)
    out.mkdir(exist_ok=True,parents=True)
    keys=sorted(geom[-1][1])
    save(out/"lanes.tsv",["block"]+keys,[[i]+[v[k] for k in keys] for i,v in geom])
    save(out/"budget.tsv",["layout","stage","part",*EVENTS,"U","share"],rows)
    save(out/"sites.tsv","layout stage part pc op operands Ir".split(),sites)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
