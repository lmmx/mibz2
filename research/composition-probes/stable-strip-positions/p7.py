"""P7. Count exact position hints on the P5 event stream."""
from collections import Counter
import csv
from pathlib import Path
import sys
import p5
from profile import save

ARCHIVE = Path(__file__).resolve().parent/"results/P5"


def events(raw, d):
    def slot(p):
        return (p >> 4) & 2047
    image, keep = {}, {}
    domain = image if d=="B" else {}
    walk = range(len(raw))
    if d=="T":
        walk = reversed(walk)
    for i in walk:
        x, y, w, _ = raw[i]
        left, right = image.get(slot(x)), domain.get(slot(y))
        if left is not None and left[:2]==(x,w):
            keep[left[2]] = i
        if right is not None and right[:2]==(y,w):
            keep[i] = right[2]
        if d in ("B","D"):
            domain[slot(x)] = (x,w,i)
        if d=="A" or (y<x if d=="T" else y>x):
            image[slot(y)] = (y,w,i)
    return keep


def old(row):
    return Counter({k:int(row[k]) for k in p5.FIELDS})


def main(trace, out):
    out.mkdir(parents=True, exist_ok=True)
    with (ARCHIVE/"counts.tsv").open() as f:
        p = {(int(r["block"]),r["rule"]):r for r in csv.DictReader(f,delimiter="\t")}
    fields = p5.FIELDS + ["direct_bytes","max_length","long_chains","fallback"]
    sums, rows, table = {}, [], []
    for r, thin, thick, counts, strips in p5.blocks(trace,217):
        k, n, m = r["block"], r["n"], r["m"]
        raw, exact = p5.endpoints(r, thin, counts, strips)
        baseline = old(p[k,"stock"])
        limit = int(p[k,"stock"]["limit"])
        labels, _ = p5.fill([(x,y,w,bytes([c])) for x,y,w,c in raw], n, m)
        _, expected = p5.induction(labels,n,m,thin,n)
        for d in "BDTAQ":
            kept = events(raw,d) if d!="Q" else exact
            assert kept.items() <= exact.items()
            if d=="D":
                assert kept == (p5.visible(raw,n,True,"lo",2048) |
                                p5.visible(raw,n,False,"lo",2048))
            if d=="A":
                assert kept.items() <= p5.visible(raw,n,True,"lo",2048).items()
            if d=="T":
                assert all(i>j for i,j in kept.items())
            live, span, lens, charged = p5.projected(raw, kept, n, d=="Q")
            direct = sum((z+4*int(z>=8191))*v for z,v in lens.items() if z>=2)
            over = sum(v for z,v in lens.items() if z>8)
            fallback = d=="Q" and over>0
            if d=="Q":
                data = baseline if fallback else old(p[k,"full"])
                if fallback:
                    direct = 0
            else:
                labels, (g,h) = p5.fill(live,span,m)
                data, proof = p5.induction(labels,span,m,thin,n)
                assert expected == proof
                stop = 256 + charged + data["put_bytes"] + data["prefix"]
                widest = max(e[2] for e in labels)
                data.update(strips=len(raw), hits=len(kept), removed_rows=n-span,
                            G=g,I=h,nodes=len(labels),initial_bytes=charged,stop=stop,
                            tape_over=int(stop>limit),widest=widest,wide=int(widest>p5.LIMIT),
                            band_change=int(data["bands"] != r["bands"]))
            data.update(direct_bytes=direct, max_length=max(lens), long_chains=over,
                        fallback=int(fallback))
            sums.setdefault(d,Counter()).update(data)
            rows.append([k,d]+[data[x] for x in fields])
    assert len(rows)==585
    vals = [x for x in fields if x not in ("max_length","widest")]
    stock = sum((old(r) for (k,d), r in p.items() if d=="stock"),Counter())
    for d,c in sums.items():
        maximum = max(x[-3] for x in rows if x[1]==d)
        credit, available = p5.prices(stock,c)
        table.append([d, maximum]+[c[x] for x in vals]+[f"{credit:.2f}",f"{available:.6f}"])
        print(d, c["hits"], "max",maximum,"larger",c["long_chains"],
              "fallback",c["fallback"],"steps",c["steps"], "allowance", round(available,4))
    save(out/"counts.tsv",["block","rule"]+fields,rows)
    save(out/"prices.tsv",["rule","max_length"]+vals+["free_ns","budget_ns_per_strip"],table)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
