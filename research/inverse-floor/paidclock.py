"""AZ paired comparisons. All times are VM diagnostics."""
import csv
from statistics import median
from math import comb


def read(path, modes, reps=15, workers=(0, 3), group=933):
    rows = {}
    with open(path + ".tsv") as f:
        for d in csv.DictReader(f, delimiter="\t"):
            k = tuple(int(d[h]) for h in ("mode", "workers", "round"))
            assert tuple(int(d[h]) for h in ("groups","bytes","fold")) == (group,838800784,2207528678264994632)
            assert k not in rows
            rows[k] = [float(d[h]) for h in ("ms", "wait_ms", "cpu_ticks", "steal_ticks")]
    assert set(rows) == {(m,w,i) for m in range(modes) for w in workers for i in range(1,reps+1)}
    return rows


def report(rows, names, pairs, reps=15, workers=(0,3)):
    rounds = range(1,reps+1)
    print("w arm ms min max wait cpu_ms steal_ms")
    for w in workers:
        for i,n in enumerate(names):
            t,q,p,s=zip(*(rows[i,w,r] for r in rounds))
            print(w,n,*[round(x,3) for x in (median(t),min(t),max(t),median(q),10*median(p),10*median(s))])
    j = max(1, (reps+1)//4)
    print('nominal median coverage',1-2*sum(comb(reps,k) for k in range(j))/2**reps)
    print("test workers paired_wall lo hi wins paired_cpu")
    for a,b in pairs:
        for w in workers:
            def paired(k):
                return sorted(rows[a,w,r][k]/rows[b,w,r][k] for r in rounds)
            p=paired(0)
            print(names[a]+"/"+names[b],w,
                  *(round(x,5) for x in (median(p),p[j-1],p[-j],sum(i<1 for i in p),median(paired(2)))))


if __name__ == "__main__":
    names=["Dkeep","Sup8","Linear8","Jump8","Jump6","Jump16"]
    report(read("paidclock",len(names)),names,[(1,0),(2,0),(3,0),(4,0),(5,0),(2,1),(3,1),(3,2),(4,3),(5,3)])
