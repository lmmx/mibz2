from statistics import median
import csv
d = {}
for x in csv.DictReader(open("locate.tsv"),delimiter="\t"):
    m=x.pop("mode")
    i=x.pop("i")
    r=x.pop("r")
    d[int(i),int(r),m]={k:int(v) for k,v in x.items()}
modes="plain low direct alias random mask absolute".split()
assert len(d)==432*3*len(modes)
for l,ii in (("artificial",[431]),("pin",range(431))):
    print(l)
    for m in modes:
        a=[d[i,0,m] for i in ii]
        n=sum(x["repeat"]*x["k"] for x in a)
        ns=[sum(d[i,r,m]["ns"] for i in ii) for r in range(3)]
        wins=[median(d[i,r,m]["ns"] for r in range(3)) for i in ii]
        rel=[d[i,r,m]["ns"]/d[i,r,"plain"]["ns"] for r in range(3) for i in ii if d[i,r,m]["k"]>=2048]
        print(f"{m:9s} ns/load {[round(x/n,4) for x in ns]} sum(median)/load {sum(wins)/n:.4f} ratio-pair {median(rel):.4f}",
              "pages",sum(x["pages"] for x in a),"peak",max(x["pages"] for x in a),
              "tagged",sum(x["top"] for x in a),"view2",sum(x["alias"] for x in a))
