"""Aggregate adaptive screens. Fitting is confined to the training split."""
import csv
from pathlib import Path
import sys
from collections import defaultdict,Counter

def read_e(name):
    data=defaultdict(Counter)
    with Path("data",f"e-{name}.tsv").open() as f:
        for row in csv.DictReader(f,delimiter="\t"):
            key=tuple(int(row[k]) for k in ("back","cap","w","extra"))
            data[key].update({k:int(row[k]) for k in ("n","entries","children","bytes","queries")})
    assert len(data)==84
    return data

def price(row,q=4.45,setup=0.294):
    return (row["queries"]*q+(row["entries"]+row["children"])*setup)/row["n"]+0.10

def choose(data,back,q=4.45,setup=0.294):
    return min((k for k in data if k[0]==back),key=lambda k:(price(data[k],q,setup),k[1],-k[2],k[3]))

if __name__=="__main__":
    train=read_e("train")
    print("policy split backward horizon width extend entries/n children/n token_B/n probes/n full fast free")
    for name in sys.argv[1:]:
        d=read_e(name)
        for direction in [0,1]:
            for policy,q,setup in [("main",4.45,.294),("fast",1.33,.294),("free",4.45,0)]:
                k=choose(train,direction,q,setup)
                v=d[k]
                print(policy,name,*k,*(f"{v[s]/v['n']:.5f}" for s in ("entries","children","bytes","queries")),
                    *(f"{x:.4f}" for x in (price(v),price(v,1.33),price(v,4.45,0))))
