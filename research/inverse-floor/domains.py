from tolls import read
from collections import Counter
a=read("domains")
assert len(a)==18*431
print("power mode strength groups->left contradictions unresolved max_round")
for p in [1,2]:
    for m in range(3):
        for j in range(3):
            z=[x for x in a if x["power"]==p and x["mode"]==m and x["level"]==j]
            assert [x["i"] for x in z]==list(range(431))
            print(p,m,j,(sum(x["old"] for x in z),sum(x["end"] for x in z)),[x["i"] for x in z if x["contradiction"]],[(x["i"],x["unresolved"]) for x in z if not x["closed"]],max(x["rounds"] for x in z))
c=Counter();n=0
for line in open('domains.log'):
    i,p,m,h,*counts=map(int,line.split())
    if p==2 and m==h==1:
        c.update(dict(enumerate(counts)))
        n+=1
assert n==431
print("group path P² interval unresolved per round",sorted(c.items()))
