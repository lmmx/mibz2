from collections import defaultdict,Counter
from tolls import read
import csv
def prior(name,rule):
    rows=csv.DictReader(open(name+'.tsv'),delimiter='\t')
    a=[x for x in rows if x["name"]==rule and x.get("w","3")=="3"]
    assert len(a)==431
    return a
def verify():
    a=read("shelf");assert len(a)==431*33
    old,b,c=read("bare")[::4],prior("align_full","low40a"),prior("phase","fixed")
    sums=defaultdict(Counter);peak=Counter();large=Counter()
    for x in a:
        i,r,h,w=[x[k] for k in ("i","rule","form","width")]
        z=[old,b,c][r][i];assert x["k"]==int(z["k"]) and x["n"]==int(z["n"])
        if r and (h==0 or (h==1 and w==1)):
            assert x["work"]==int(z["work2" if h else "work"])
        assert x["work"]==4*x["k"]+8*x["m1"]+24*x["m2"]
        assert x["m2"]<=x["m1"]<=x["k"]
        y=r,h,w
        x["alloc"]=64*((x["slots"]+15)//16)
        x["waste"]=4*(x["slots"]-x["stores"])
        if h>=2:
            assert x["active"]*64==x["alloc"] and x["stores"]==x["headers"]+x["k"]
            assert x["headers"]*(w-1)>=x["k"] and x["headers"]>=x["classes"]
        peak[y]=max(peak[y],x["slots"])
        large[y]+=x["slots"]>1<<20
        sums[y].update(x)
    print("rule form width visits heads classes alloc_B touched_B unfilled_B peak_slots over20 one_slot m1 m2 ms")
    for y in sorted(sums):
        s=sums[y]
        assert s['n']==209706557
        print(*y,s["k"],s["headers"],s["classes"],s["alloc"],s["active"]*64,s["waste"],peak[y],large[y],s["one"],s["m1"],s["m2"],round(s["work"]*4/49050000,6))
if __name__=="__main__":verify()
