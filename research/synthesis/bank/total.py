import csv,sys
from collections import Counter
x={}
for z in csv.DictReader(open(sys.argv[1])):
    y={i:int(j) for i,j in z.items()}
    if y["n"]<10000: continue
    a=x.setdefault((y["limit"],y["byte"]),Counter())
    a["blocks"]+=1
    a["max"]=max(a["max"],y["peak"])
    a.update(y)
for k in x:print(k,dict(x[k]))
