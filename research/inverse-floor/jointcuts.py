from collections import Counter
from tolls import read
s=read("jointcuts")
assert len(s)==862
for j,cut,mixed in ((0,2451633,426625),(1,1482239,293689)):
    v=Counter()
    for x in s[j::2]:
        v.update(x)
        u,c,m=x["unit"],x["boundary"],x["run"]
        assert u==2*j+2
        assert u*x["loss"]+c*x["cuts"]+m*x["mixed"]==x["bound"]
    lim=v["start"]//(100 if j else 1000)
    solo=u*lim+c*cut+m*mixed
    excess=v["bound"]-solo
    print("price",u,c,m,"limit",lim,"sum_minima_upper",solo,"minimum",v["bound"],"excess",excess)
    print("loss",v["loss"],"splits",v["cuts"],"mixed",v["mixed"])
    print("at fewest splits >= mixed",mixed+(excess+m-1)//m)
    print("at fewest mixed >= splits",cut+(excess+c-1)//c)
