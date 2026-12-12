import csv
from collections import Counter
from last import D,check,lower
from just import group
from tolls import read
def verify():
    a=[{k:float(v) if k in ["bits","price"] else int(v) for k,v in r.items()} for r in csv.DictReader(open("waiting.tsv"),delimiter="\t")]
    w=sorted(set(x["width"] for x in a))
    assert len(w)==18 and len(a)==431*len(w)
    ref=read("just")
    ass=next(list(map(int,x["assignment"])) for x in csv.DictReader(open("reorder_dispatch.tsv"),delimiter="\t") if x["B"]=="11" and x["width"]=="2")
    print("width sumwork_ms first_ms paid_ms B11_ms B7_ms B4_ms B3_ms lower_B low_info_MB simple_MB mean_hold peak_hold peak_output")
    last=None
    for v in w:
        z=[x for x in a if x["width"]==v];s=Counter()
        for i,x in enumerate(z):
            assert x["i"]==i and x["work"]==4*x['k']+8*x["m1"]+24*x["m2"]
            assert x["paid"]==x["work"]+2*x["g"]+x["drain"]
            assert x["lines"]<=x["g"]+1<=512
            assert x['bits']-1e-5<=x['price']
            assert x['active']==ref[i]['active'] and x['work']>=ref[i]['fast']
            if last:assert x["work"]>=last[i]["work"]
            s.update(x)
        last=z
        q=list(group(z,"paid"))
        costs=[round(check(q,ass,b)[0]/4905000,6) for b in [11,7,4,3]]
        allowed=[b for b in range(1,51) if lower(q,b)[0]<=D]
        print(v,*[round(x*4/49050000,6) for x in [s["work"],2*s["g"],s["paid"]]],*costs,min(allowed,default="-"),
              round(s["bits"]/8e6,5),round(s["price"]/8e6,5),round(s["lag"]/s["active"],2),
              max(x["delay"] for x in z),max(x["peak"] for x in z))
if __name__=="__main__":verify()
