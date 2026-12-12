import csv
from collections import Counter
def verify():
    r=[{k:float(v) if k in ["price","bound"] else int(v) for k,v in row.items()} for row in csv.DictReader(open("early.tsv"),delimiter="\t")]
    assert len(r)==431*2
    for i in (0,1):
        a=r[i::2];s=Counter()
        for j,t in enumerate(a):
            assert t["i"]==j and t["hot"]==i
            s.update(t)
        print("warm",i,"sum peak")
        for k in s:print(k,s[k],max(row[k] for row in a))
        print("gap cases",[(z["i"],z["price"]-z["bound"]) for z in a if z["price"]-z["bound"]>0.0001][:10])
        print("depth %",s["steps"]*100/s["m"],"raw %",s["raw"]*100/209706557,"lines %",s["contacts"]*100/s["f"])
if __name__=="__main__":verify()
