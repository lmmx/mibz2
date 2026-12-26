"""Find the affected cuts under each of the five exact-match projections."""
from bisect import bisect_right
from collections import Counter
import csv
from itertools import accumulate
from pathlib import Path
import sys

import p5
import p7
from profile import save

HERE = Path(__file__).resolve().parent


def seal(pieces,thin):
    ends = list(accumulate(thin))
    output = []
    rank = 0
    for src, dst, span, word in pieces:
        assert src == rank
        while span:
            c = bisect_right(ends,rank)
            w = min(ends[c]-rank,span)
            assert w > 0
            output.append((rank,dst,w,word+bytes([c])))
            span -= w
            dst += w
            rank += w
    assert rank == ends[-1]
    return output


def cuts(r):
    nonliteral = [p for p in r if len(p[3])>1]
    seams = {}
    for a,b in zip(r,r[1:]):
        assert a[0]+a[2]==b[0]
        if len(a[3])==1 and a[3]==b[3] and a[1]+a[2]==b[1]:
            seams[b[0]] = (a[2],b[2])
    return nonliteral, seams, {a[0] for a in r}


def check(expected, test):
    # Compare the piecewise affine translations, including each final byte.
    i=j=rank=0
    while i<len(expected) and j<len(test):
        a,b = expected[i],test[j]
        assert a[0]<=rank<a[0]+a[2] and b[0]<=rank<b[0]+b[2]
        assert a[1]-a[0]==b[1]-b[0] and a[3]==b[3]
        rank = min(a[0]+a[2], b[0]+b[2])
        i += int(rank==a[0]+a[2])
        j += int(rank==b[0]+b[2])
    assert i==len(expected) and j==len(test)


def main(trace,out):
    out.mkdir(parents=True,exist_ok=True)
    expected_counts = {}
    for group in ("P5","P7"):
        with (HERE/f"results/{group}/counts.tsv").open() as f:
            for row in csv.DictReader(f,delimiter="\t"):
                expected_counts[int(row["block"]),row["rule"]] = row
    detail, sums = [], {}
    for r, thin, _, counts, strips in p5.blocks(trace,217):
        k, n, m = r["block"], r["n"], r["m"]
        raw, exact = p5.endpoints(r, thin, counts, strips)
        sets = dict(stock={}, full=exact)
        sets["f-lo"] = p5.visible(raw,n,True,"lo",2048)
        sets.update({d:p7.events(raw,d) for d in "BDT"})
        for d,choice in sets.items():
            live, span, lens, initial = p5.projected(raw, choice, n, d=="full")
            edges, gaps = p5.fill(live,span,m)
            pieces = []
            stats, proof = p5.induction(edges,span,m,thin,n,pieces)
            ref = expected_counts[k,d]
            for name,v in stats.items():
                assert v==int(ref[name])
            rows = seal(pieces,thin)
            assert len(rows)==stats["bands"] and len(edges)==int(ref["nodes"])
            assert initial==int(ref["initial_bytes"]) and list(gaps)==[int(ref["G"]),int(ref["I"])]
            records, seams, starts = cuts(rows)
            if d=="stock":
                old, old_seams, old_starts, old_records = rows, seams, starts, records
            check(old,rows)
            removed, added = old_starts-starts, starts-old_starts
            joined = [old_seams[p] for p in removed if p in old_seams]
            c = Counter(bands=len(rows), literal=len(rows)-len(records), seams=len(seams),
                        nonliteral=len(records), long=sum(len(a[3])>16 for a in records),
                        changed=int(records != old_records), removed=len(removed), added=len(added),
                        joined=len(joined), both_lt64=sum(max(a,b)<64 for a,b in joined),
                        one_lt4=sum(min(a,b)<4 for a,b in joined),
                        one_lt8=sum(min(a,b)<8 for a,b in joined),
                        l_lt4=sum(a[2]<4 and len(a[3])==1 for a in rows),
                        l_lt8=sum(a[2]<8 and len(a[3])==1 for a in rows),
                        blocks=1)
            sums.setdefault(d,Counter()).update(c)
            detail.append((k,d,c))
    keys = list(sums["stock"])
    assert len(detail)==117*6
    save(out/"counts.tsv",["block","rule"]+keys,[[k,d,*[x[f] for f in keys]] for k,d,x in detail])
    save(out/"summary.tsv",["rule"]+keys,[[d,*[x[f] for f in keys]] for d,x in sums.items()])
    for d,c in sums.items():
        print(d,"nonliteral",c["changed"],"added",c["added"],"merged",c["joined"],
              "other",c["removed"]-c["joined"],
              "both<64",round(c["both_lt64"]/max(c["joined"],1),5),
              "coalescible saved",round(1-c["seams"]/sums["stock"]["seams"],5))


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
