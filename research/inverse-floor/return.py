from collections import Counter
from statistics import median
from tolls import read
s=read("return")
a=[x for x in read("waves") if x["mode"]==2 and x["data"]]
b=read("frontiers")
assert len(a)==len(b)==len(s)==431
total=Counter();large=[]
for x,y,z in zip(s,a,b):
    for k in "i heads lines k".split():assert x[k]==y[k]
    assert x["levels"]==z["levels"] and x["pieces"]>=z["bydepth"] and x["pieces"]<=z["pieces"]
    total.update(x)
    if x["n"]>=450000:large.append(x)
assert len(large)==233
print("k sum max median_large")
for k in "n runs index anchors k heads lines levels tiles pieces intervals returns ordinary live temp build draw".split():
    print(k,total[k],max(x[k] for x in s),median(x[k] for x in large))
print("first depth(large median) translated_ranks(%) pieces(%) links(%)")
for e in range(11):
    j=str(2**e)
    print(j,median(x["depth"+j] for x in large),*(round(total[k+j]*100/total[v],3) for k,v in zip(["weight","step","link"],["n","pieces","k"])))
