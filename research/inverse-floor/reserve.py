from collections import Counter
from tolls import read
import csv
from last import check,D
from just import group
r=read("reserve");a=read("just")
assert len(r)==3*len(a)==1293
for k in [0,1,2]:
    rows=r[k::3]
    print("mode",k,"sum peak");s=Counter()
    for x,y in zip(rows,a):
        assert x["i"]==y["i"] and x["kind"]==k and x["m"]==y["k"]
        assert x["f"]==y["active"]
        assert x["paid"]==y['fast' if k==2 else 'work']+2+x["drain"]
        x["n"]=y["n"];x["decoded"]=y["decoded"]
        s.update(x)
    for key in s:print(key,s[key],max(b[key] for b in rows))
    print("visited%",s['steps']*100/s['m'],"raw%",s['raw']*100/s['n'])
    jobs=list(group(rows,"paid"))
    for ctl in csv.DictReader(open("reorder_dispatch.tsv"),delimiter="\t"):
        if ctl["B"]=="11" and ctl["width"]=="2":
            z=check(jobs,list(map(int,ctl['assignment'])),11)
            print(z,"margin",D-z[0],"ms",z[0]/4905000)
