"""Read-only P13 accounting on the P11 training data. All sizes in u32s unless named."""
from collections import Counter
import csv
from pathlib import Path
import sys

import p11
from profile import save, sha

HERE = Path(__file__).resolve().parent


def table(name):
    with (HERE/"results"/(name+".tsv")).open() as f:
        return list(csv.DictReader(f,delimiter="\t"))


def by_block(name):
    return {int(r["block"]): {k: int(v) for k, v in r.items()}
            for r in table(name) if r["block"]!="total" and int(r["block"])<217}


def inventory(b,r,t):
    s,m = r["strips"],b.m
    assert r["captured"] and s==t["strips"] and m==r["m"]
    assert r["bands"]==t["bands"]==len(b.bands)
    A=12*s+12
    need=max(5*s+A,m)
    fused=max(m,2*s)+A+1024
    assert r["edge_cap"]>=need
    c=Counter(blocks=1, strips=s, bands=len(b.bands), edges=m, normal=need, fused=fused,
              edge_cap=r["edge_cap"], front_cap=r["strip_cap"],
              loan_extra=A+1024, loan_after=max(0,A+1024-3*s),
              copy_first=3*s, pairs_excess=max(0,2*s-m))
    ok={"capacity":fused<=r["edge_cap"],"loan":A+1024+3*s<=r["strip_cap"],
        "copyloan":A+1024<=r["strip_cap"]}
    limit=(0x7fffffff>>b.bits)+1
    actual=len(b.words)
    no_hits=256+t["short_bands"]+t["long_bands"]
    guard=512+t["short_nodes"]+t["long_nodes"]
    assert actual<=no_hits<=guard
    assert (0xffffffff>>b.bits)+1>=limit
    c.update(actual_codes=actual, all_codes=no_hits, bound_codes=guard,
             lane_limit=limit)
    for name,n in [("exact",actual),("nodup",no_hits),("d5",guard)]:
        ok[name]=m>=256 and n<=limit
    for name,can in ok.items():
        c[name+"_blocks"]=int(can)
        c[name+"_bands"]=len(b.bands)*can
    # A band [begin,end) enters slow if an unconsumed interior boundary lies
    # in it, including the case where the previous band stopped exactly there.
    for spans,chunks in zip(b.ranges,b.chunks):
        cuts=[start for start,_ in chunks[1:]]
        j=0
        for begin,end in spans:
            start=j
            while j<len(cuts) and cuts[j]<end:
                assert begin<=cuts[j]
                c["aligned"]+=int(cuts[j]==begin)
                j+=1
            if start<j:
                c["slow"]+=1
                c["slow_rows"]+=end-begin
        assert j==len(cuts)
        c["refills"]+=j
    # Codes are allocated in seal order. Only LONG values are reused.
    first=256
    for _,_,code in b.bands:
        n,_=b.words[code]
        if code<256:
            assert n==1
            c["literal"]+=1
            continue
        assert code<=first
        hit=code<first
        first+=not hit
        if n<=16:
            assert not hit
            c["short"]+=1
        else:
            c["long"]+=1
            c["long_bytes"]+=n
            c["hit"]+=hit
            c["hit_bytes"]+=n*hit
    assert first==actual and c["hit"]==no_hits-actual
    assert all(c[k]==t[k+"_bands"] for k in ("literal","short","long"))
    return c


def simulate(rows,workers,scheme):
    cap=[0]*workers
    size=[0]*workers
    legal=live=z=0
    observed=0
    for k,(block,c) in enumerate(rows):
        i=k%workers
        target=c["normal"]
        top=c["fused"]
        if scheme=="grow" and c["d5_blocks"]:
            target=max(target,top)
        if cap[i]<target:
            cap[i]=max(4,target,cap[i]*2)
        if workers==1 and scheme!="grow":
            observed+=cap[i]==c["edge_cap"]
        if scheme!="base" and c["d5_blocks"] and cap[i]>=top:
            legal+=1
            live+=c["bands"]
            target=max(target,top)
        z+=max(0,target-size[i])
        size[i]=max(size[i],target)
        assert cap[i]>=size[i]
    return [workers,scheme,legal,live,z,sum(cap),max(cap),observed]


def main(work,out):
    old,term,stock=map(by_block,("P3","P1","stock"))
    assert set(old)==set(term)=={k for k,r in stock.items() if r["captured"]}
    trace=work/"p11.trace"
    assert sha(trace.read_bytes())==table("P11/inputs")[0]["trace_sha256"]
    rows=[]
    total=Counter()
    with trace.open("rb") as f:
        src=p11.Reader(f)
        for i,r in old.items():
            c=inventory(p11.Block(src,r),stock[i],term[i])
            rows.append((i,c))
            total+=c
        assert not f.read(1)
    keys=sorted(set().union(*(set(c) for _,c in rows)))
    out.mkdir(parents=True,exist_ok=True)
    save(out/"counts.tsv",["block"]+keys,[[i]+[c[k] for k in keys] for i,c in rows+[("total",total)]])
    sims=[simulate(rows,n,m) for n in (1,10) for m in ("base","fit","grow")]
    save(out/"workers.tsv","workers scheme blocks bands init_words cap_sum cap_max matched_1w".split(),sims)
    print(dict(total))
    for s in sims:
        print(*s)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
