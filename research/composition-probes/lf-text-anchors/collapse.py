"""Price image restriction and doubling. Fit on train and replay exactly."""
from collections import Counter,defaultdict
from pathlib import Path
import csv,sys

P = [1,2,4,8,16,32]
MAX = 64
# Costs are in picoseconds.
def read(name):
    sums=defaultdict(Counter)
    keys=set()
    with Path("data","i-"+name+".tsv").open() as f:
        for row in csv.DictReader(f,delimiter="\t"):
            r={k:int(v) for k,v in row.items()}
            key=r["id"],r["cap"],r["b"]
            assert key not in keys
            keys.add(key)
            r["scan"]=(r["n"]+63)//64
            for j in P:
                assert r["k"+str(j)]<=r["f"+str(j)]<=r["rows"]
                if j>1: assert r["k"+str(j)]>=r["k"+str(j//2)]
            sums[r["cap"],r["b"]].update(r)
    assert len(keys)==2*(MAX+1)*{"train":117,"held":116,"distinct":256}[name]
    with Path("data","h-"+name+".tsv").open() as f:
        refs=defaultdict(Counter)
        for row in csv.DictReader(f,delimiter="\t"):
            r={k:int(v) for k,v in row.items()}
            refs[r["cap"]].update(r)
    for h in [8,32]:
        r=refs[h]
        x=sums[h,0]
        assert x["n"]==x["rows"]==r["n"] and x["q"]==r["queries"]
        assert x["k1"]==x["posted"]==r["entries"] and x["base"]==r["entries"]+r["forward"]
        for b in range(1,MAX+1):
            u,v=sums[h,b-1],sums[h,b]
            assert u['rows']>=v['rows']
            for j in P:
                assert u["k"+str(j)]>=v["k"+str(j)]
    return sums

def cost(data,h,b,j,op,lookup,restriction):
    r=data[h,b]
    if op==0:
        return (b,j*2),r["k"+str(2*j)]*(lookup+294)
    assert op in P and op<=j
    return (b+op,j),restriction*(r["f"+str(op)]+r["scan"])

def solve(data,lookup,restriction):
    best=None
    for h in [8,32]:
        x=data[h,0]
        setup=x["base"]*1330+x["posted"]*294+x["n"]*100
        dp={(0,1):(setup,())}
        for b in range(MAX+1):
            for j in P:
                t,ops=dp[b,j]
                full=t+4450*data[h,b]["q"+str(j)]
                item=full,h,b,j,ops
                best=min(best,item) if best else item
                choices=[d for d in P if d<=j and b+d<=MAX]
                if j<32: choices.append(0)
                for d in choices:
                    dst,fee=cost(data,h,b,j,d,lookup,restriction)
                    cand=t+fee,ops+(d,)
                    if dst not in dp or cand<dp[dst]:
                        dp[dst]=cand
    return best

def score(name,d,key,lookup,restriction):
    total,h,b,j,ops=key
    x=d[h,0]
    setup=x["base"]*1330+x["posted"]*294+x["n"]*100
    n=x["n"]
    sq=img=0
    state=(0,1)
    for op in ops:
        state,fee=cost(d,h,*state,op,lookup,restriction)
        if op: img+=fee
        else: sq+=fee
    assert state==(b,j)
    query=d[h,b]["q"+str(j)]*4450
    fees=setup+img+sq+query
    if name=="train": assert total==fees
    print(name,lookup,restriction,h,b,j,",".join("S" if not op else str(op) for op in ops) or "-",
          *(f"{v/(n*1000):.6f}" for v in [setup,img,sq,query,fees]))

if __name__=="__main__":
    train=read("train")
    for name in sys.argv[1:]:
        d=train if name=="train" else read(name)
        print("split H b rows/n k1/n k8/n k32/n f1/n k8_after/k8_before")
        for h in [8,32]:
            for b in [0,1,2,4,8,16,32,64]:
                r=d[h,b]
                print(name,h,b,*(f"{r[k]/r['n']:.6f}" for k in ("rows","k1","k8","k32","f1")),
                      f"{r['k8']/d[h,0]['k8']:.4f}")
        print("split lookup_ps restrict_ps H b j actions setup+store restrict square query total")
        for l in [1330,294]:
            for c in [294,0]:
                score(name,d,solve(train,l,c),l,c)
