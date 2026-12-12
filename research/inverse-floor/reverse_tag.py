"""A single cycle loses actual comparison capacity under a richer key."""
from itertools import permutations,product
from collections import Counter
from math import factorial,prod
from orbitals import necklaces
g=[0,1,1,1,2,2,2,2]
f=[4,0,5,6,3,1,7,2]
groups=[[i for i,y in enumerate(g) if y==a] for a in range(3)]
def label(x,prev):
    y=x
    for n in range(len(g)):
        y=f.index(y) if prev else f[y]
        if g[y]!=g[x]:return n
    raise AssertionError
def show(before,after):
    tag=[(label(x,True) if before else 0,label(x,False) if after else 0) for x in range(len(g))]
    answers={};mult=Counter();ex=None
    for perm in product(*(permutations(a) for a in groups)):
        owner=sum(perm,())
        view=[]
        for part in perm:
            order=sorted(part,key=lambda x:(tag[x],owner.index(f[x])))
            view.extend(order.index(x) for x in part)
        d=tuple(view)
        if d in answers and not ex:ex=(answers[d],owner,d)
        answers[d]=owner;mult[d]+=1
    print("before",before,"after",after,"tags",tag,"digits",len(answers),"hist",sorted(Counter(mult.values()).items()),"collision",ex)
    return len(answers)
if __name__=="__main__":
    print("cycle",necklaces(g,f))
    assert len(necklaces(g,f))==1
    a=show(0,0);b=show(1,0);c=show(0,1);d=show(1,1)
    assert b<a==prod(factorial(len(t)) for t in groups)
