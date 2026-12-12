import numpy as np
a=np.loadtxt("compulsory.tsv",skiprows=1,dtype=np.int64)
assert a.shape==(56250,21)
assert (a[:,5:].sum(axis=1)==a[:,4]).all()
assert np.all(a[:,4]>=a[:,3]) and a[:,2].sum()==71778529
service=4109761584
budget=4114314000
slack=budget-service
print("service",service,"slack",slack,"active, steps, flex, fixed",a[:,1:5].sum(axis=0).tolist())
def bound(n,h=0):
    return int(np.maximum(0,n-h).sum())
def tab(h):
    fixed=bound(a[:,5:],h)
    flex=bound(a[:,3],16*h)
    assert fixed>=flex
    c=(flex+8)//9
    return (h,fixed,flex,c,slack-c,round((service+c)/49050000,6))
print("h fixed_words flex_words unaligned_cycles slack min_ms")
for h in [*range(33),40,64,128,256]:print(*tab(h))
for fields,rate in [(a[:,3],16),(a[:,5:],1)]:
    for r in [9,8,16]:
        def ok(h):return (bound(fields,h*rate)+r-1)//r<=slack
        print("first not ruled out",rate,r,next(h for h in range(432) if ok(h)))
