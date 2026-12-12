from collections import Counter
from tolls import read
from last import lower,D,check
from reverse import assign
from just import group
import csv
v=read("rootline")
assert len(v)==862
a=[x for x in read("rack") if x["rule"]==1 and not x["how"] and x["cap"]==4]
for power in [1,2]:
    s=Counter();peak=Counter()
    for x,y in zip(v[power-1::2],a):
        assert x["power"]==power
        for k in "i n k heads lines".split():assert x[k]==y[k]
        if power==1:y["decoded"]=x["decoded"]
        else:assert y["decoded"]==x["decoded"]
        s.update(x)
        for k in x:peak[k]=max(peak[k],x[k])
    assert len(a)==431
    print("one copy",power)
    for k in "n k decoded seeds heads lines load discover assign link emit read".split():print(k,s[k],peak[k])
    print("data + standard wire framing",s["lines"]*64+28*431)
with open("rootservice.tsv","w") as out:
    fields=list(a[0].keys())
    w=csv.DictWriter(out,fieldnames=fields,delimiter="\t",lineterminator="\n");w.writeheader();w.writerows(a)
q=list(group(a,"work"))
assert len(q)==933 and sum(n for _,n in q)==838800784
print("sum ms",sum(w for w,n in q)/49050000)
fixed=next(list(map(int,x["assignment"])) for x in csv.DictReader(open("reorder_dispatch.tsv"),delimiter="\t") if (x["B"],x["width"])==("11","2"))
with open("rootdispatch.tsv","w") as out:
    print("v","B","width","done","send","idle","gap","moves","assignment",sep="\t",file=out)
    for b in range(3,12):
        lo,i,_=lower(q,b)
        # A pre-existing order, then the standard reverse assignments
        # if their terminal subset is still the maximizing one.
        best=None
        for width in range(0,7):
            if width==0:
                order=fixed;done,end,idle=check(q,order,b);moves=gap=0
            else:
                if i!=len(q)-11:continue
                done,end,idle,gap,moves,order=assign(q,b,width)
            assert done>=lo
            print(3,b,width,done,end,idle,gap,moves,''.join(map(str,order)),sep="\t",file=out)
            best=min(best or (done,width,idle),(done,width,idle))
        print("B",b,"lower",lo,"first",i,"fixed",check(q,fixed,b),"best",best,"ms",best[0]/4905000,"slack",D-best[0])
