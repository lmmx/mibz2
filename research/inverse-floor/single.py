import statistics,csv
d={}
for r in csv.DictReader(open("single.tsv"),delimiter="\t"):
    m=r.pop("mode");i=int(r.pop("round"))
    d.setdefault(m,{})[i]={k:int(v) for k,v in r.items()}
assert len(d)==5 and all(len(r)==7 for r in d.values())
def vec(m,k):return [r[k] for i,r in sorted(d[m].items())]
def rat(m,n,k):return [a/b for a,b in zip(vec(m,k),vec(n,k))]
def pr(t):
    t=sorted(t)
    return "%.5f [%.5f,%.5f]"%(statistics.median(t),t[1],t[-2])
print("×1 serial VM diagnostic ms, ratio to reference [2,6]; live logical peak & retained capacity B")
for m in d:
    print(m,*[round(statistics.median(vec(m,k))*1e-6,3) for k in ('setup','render','combined')],*[pr(rat(m,"reference",k)) for k in ('render','combined')],*[max(vec(m,k)) for k in ('core','live','actual','grant')])
for m,n in (('cursor','raw'),('bound','raw'),('cache','bound')):
    print(m+'/'+n,*[pr(rat(m,n,k)) for k in ('setup','render','combined')])
