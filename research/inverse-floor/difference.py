from collections import Counter,defaultdict
import csv

def gather(filename,keys,maxima):
    out=defaultdict(Counter)
    seen=defaultdict(set)
    with open(filename+".tsv") as f:
        for raw in csv.DictReader(f,delimiter="\t"):
            row={k:int(x) for k,x in raw.items()}
            key=tuple(row.pop(k) for k in keys.split())
            b=row.pop("block")
            assert b not in seen[key]
            seen[key].add(b)
            for k,x in row.items():
                d=out[key]
                d[k]=max(d[k],x) if k in maxima.split() else d[k]+x
    assert all(v==set(range(431)) for v in seen.values())
    return out
if __name__ == "__main__":
    r=gather("difference","h shift","indexed capacity")
    print("h S",*r[(1,0)])
    for k in sorted(r):
        d=r[k];print(*k,*d.values())
        for field in "n narrow visits heads proper entrances active letters frag runs updates touched changed".split():
            assert d[field]==r[(k[0],0)][field]
