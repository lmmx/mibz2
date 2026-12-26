"""Replay the control flow of the existing BM8 loop, then use actual PC counts."""
from collections import Counter,defaultdict
import csv
from pathlib import Path
import sys

import p4,p5,p14,p17,p18
from inventory import blocks
from profile import sha,save
from score import EVENTS

HERE=Path(__file__).resolve().parent
LABELS=("exact","partial","empty_x","empty_y","both")
BRANCH={
    "D":(51,251,280,(56,63,96,99,103,105,114,140,158,166,183,214,231,233)),
    "J":(52,258,287,(58,65,101,104,108,110,119,146,164,172,190,221,238,240))
}


def classes(edges,n,original):
    # Prefix ends. Terminal intervals are ordered in [-m,0].
    a={e[0]:e for e in edges}
    b={e[1]:e for e in edges}
    freq=Counter()
    d=n
    while d:
        x=a.pop(d)
        y=b.pop(d)
        _,j,aw,wx=x
        k,_,bw,wy=y
        assert x!=y and a.pop(k)==y and b.pop(j)==x
        w=min(aw,bw)
        assert 0<w<=d
        z=(wx==0,wy==0)
        if all(z):
            name="exact" if (d,w) in original else "partial"
        elif z[0]:
            name="empty_x"
        elif z[1]:
            name="empty_y"
        else:
            name="both"
        d-=w
        cmp=(aw>bw)-(aw<bw)
        adjacent=(k if aw<=bw else j)==d
        freq[name,cmp,adjacent,wx>32,wy>32,d==0]+=1
        if aw!=bw:
            if aw<bw:
                u,v,h,r=k-w,d,bw-w,wy
            else:
                u,v,h,r=d,j-w,aw-w,wx
            assert u not in a and v not in b
            a[u]=b[v]=(u,v,h,r)
        assert k not in a and j not in b
        a[k]=b[j]=(k,j,w,wx+wy)
    return freq


def census(work):
    seen=defaultdict(Counter)
    for r,thin,thick,rows,strips in blocks(work/"stock.trace",217):
        raw,_=p5.endpoints(r,thin,rows,strips)
        n,m=r["n"],r["m"]
        G,I=[p18.gaps(raw,k,n,m) for k in range(2)]
        hits=p18.intersect(G,I)
        whole=[row for row in hits if row[-1]]
        original={(h,h-l) for l,h,*_ in whole}
        for rule,holes in (("stock",[]),("whole",whole),("all",hits)):
            project,remaining,edges,_=p18.projection((G,I),holes,m,n)
            weighted=[(a,b,w,0) for a,b,w,s in edges]
            weighted.extend((project(x+w),project(y+w),w,1) for x,y,w,c in raw)
            v=classes(weighted,remaining,original if rule=="stock" else set())
            assert sum(v.values())+len(holes)==r["steps"]
            if rule=="stock":
                assert sum(k for tag,k in v.items() if tag[0]=="exact")==len(whole)
            assert sum(k for tag,k in v.items() if tag[0] in LABELS[:2])==len(hits)-len(holes)
            seen[rule].update(v)
    return seen


def paths(code,l,freq):
    start,stop,ret,branches=BRANCH[l]
    counts=defaultdict(Counter)
    index={k:i for i,k in enumerate(code)}
    items=list(code.items())
    assert items[ret-1][1][0]=="ret"
    # Before and after the loop both live terminals are nonzero.
    for i in [*range(start),*range(stop,ret)]:
        counts[items[i][0]]["fixed"]=117
    for (tag,cmp,adj,bigx,bigy,last),n in freq.items():
        choices=dict(zip(branches,(
            False,True,tag in ("exact","partial","empty_x"),tag=="empty_y",bigy,bigx,False,
            cmp>=0,adj,cmp==0,adj,adj,last,True),strict=True))
        i=start
        for count in range(135):
            pc,(op,args)=items[i]
            counts[pc][tag]+=n
            if op.startswith("j") and (op=="jmp" or choices[i]):
                i=index[int(args.split()[0],16)]
            else:
                i+=1
            if i in (start,stop):
                break
        assert i==(stop if last else start)
    return counts


def weighted(l,code,log,pred,ref,calls):
    shifted=Counter()
    by=defaultdict(Counter)
    live=[]
    for pc in code:
        current=log[pc]
        n=sum(ref[pc].values())
        assert current["Ir"]==n,(l,hex(pc),current["Ir"],n,code[pc])
        if not n:
            assert not pred[pc],(hex(pc),pred[pc])
            continue
        for name,k in pred[pc].items():
            # Estimate changed data and branch misses at a shared instruction by frequency.
            for event in EVENTS:
                by[name][event]+=k*current[event]/n
        delta=sum(pred[pc].values())-n
        if delta:
            for key in EVENTS:
                shifted[key]+=delta*current[key]/n
        live.append((pc,n,delta))
    assert set(log)<=set(code)
    for pc,v in calls.items():
        assert ref[pc]==pred[pc] and set(ref[pc])=={"both"}
        by["both"].update(v)
    return by,shifted,live


def main(work,out):
    out.mkdir(parents=True,exist_ok=False)
    shapes=census(work)
    save(out/"shapes.tsv","projection class compare adjacent big_x big_y last count".split(),
         [[r,*k,n] for r,freq in shapes.items() for k,n in sorted(freq.items())])
    with (HERE/"results/P17/sizes.tsv").open() as f:
        digests={v["layout"]:v["sha256"] for v in csv.DictReader(f,delimiter="\t")
                 if v["arm"]=="q3" and v["mode"]=="sim"}
    with (HERE/"results/Q3/arcs.tsv").open() as f:
        actual={v["layout"]:Counter({key:int(v[key]) for key in EVENTS})
                for v in csv.DictReader(f,delimiter="\t") if v["arc"]=="eliminate"}
    detail,groups,products=[],[],[]
    for l in "DJ":
        stem=f"q3-sim-{l}"
        pc=p4.asm(work/(stem+".asm"),p4.HOT["bm8"])
        assert sha("".join(p17.relative_text(pc)).encode())==digests[l]
        paid,calls,_=p14.read(work/(stem+"-wiki-217.cg"),p4.HOT["bm8"])
        original=paths(pc,l,shapes["stock"])
        target=p14.units(actual[l])
        for rule,freq in shapes.items():
            projection=paths(pc,l,freq)
            members,delta,addresses=weighted(l,pc,paid,projection,original,calls)
            total=sum(members.values(),Counter())
            assert all(abs((total[key]-actual[l][key])-delta[key])<.001 for key in EVENTS)
            if rule=="stock":
                assert all(abs(total[k]-actual[l][k])<.001 for k in EVENTS)
                for addr,n,_ in addresses:
                    detail.append([l,addr-min(pc),pc[addr][0],n,
                                   *[original[addr][kind] for kind in ("fixed",*LABELS)]])
            for name,row in sorted(members.items()):
                contacts=sum(n for key,n in freq.items() if key[0]==name) or 117
                u=p14.units(row)
                groups.append([l,rule,name,contacts,f"{u:.3f}",f"{u/target:.7f}",
                               f"{u/contacts:.4f}",f"{row['Ir']/contacts:.4f}",
                               *[f"{row[k]:.3f}" for k in EVENTS]])
            issue=-delta["Ir"]/4
            removed=target-p14.units(total)
            other=sum(p14.units(x) for k,x in members.items() if k in LABELS[2:])
            products.append([l,rule,*[f"{v:.5f}" for v in (
                target,p14.units(total),removed,removed/target,issue,2*removed-issue,other)]])
    save(out/"pc.tsv",["layout","offset","opcode","paid","fixed",*LABELS],detail)
    save(out/"costs.tsv","layout projection class count U share U_each Ir_each".split()+EVENTS,groups)
    save(out/"savings.tsv","layout projection old new saving fraction issue twice_misses other".split(),
         products)
    for row in groups:
        if row[1]=="stock":
            print(*row[:8])
    for row in products:
        print(*row)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
