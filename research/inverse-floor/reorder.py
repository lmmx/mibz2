from collections import Counter
from tolls import read
from last import D,lower,check
from reverse import assign

def groups(items):
    n=raw=w=0
    for item in items*4:
        raw+=item["n"];n+=item["decoded"];w+=item["work"]
        if raw>=450000:
            yield w,n
            n=raw=w=0
    if n:yield w,n

a=read("reorder")
b=read("saving")
assert len(a)==len(b)==431
s=Counter()
for x,y in zip(a,b):
    for k in "i n k depth m1 m2 work".split():assert x[k]==y[k]
    assert x["permutation"]==y["orders"]
    s.update(x)
print("field sum x1 peak")
for k in s:print(k,s[k],max(x[k] for x in a))
print("bytes, active",sum(8+64*((x["n"]+15)//16) for x in a),64*s["active"])
print("ms",s["work"]*4/49050000,"slack",4114314000-s["work"]*4)
g=list(groups(a));assert len(g)==933
d=1
while lower(g,d)[0]>D:d+=1
print("consumer floor",d,"bound",lower(g,d)[0],"previous",lower(g,d-1)[0])
with open("reorder_dispatch.tsv","w") as out:
    print("v","B","width","done","send","idle","gap","moves","assignment",sep="\t",file=out)
    for rate in range(d,d+3):
        for w in range(1,7):
            done,send,idle,gap,steps,ass=assign(g,rate,w)
            assert (done,send,idle)==check(g,ass,rate)
            print(rate,w,done,D-done,idle,gap)
            print(2,rate,w,done,send,idle,gap,steps,"".join(map(str,ass)),sep="\t",file=out)
