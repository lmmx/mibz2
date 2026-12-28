"""random files of the model: how often is ours above shipped by more than 5%, by policy; and for equal times (the same order in both)"""
import sys, random, poolsim as p
W,n=int(sys.argv[1]),int(sys.argv[2])
pol=[("own",False),("swap32","fit"),("swap32","last"),("swap32","lastfit"),("swap32","lastfit2"),("swap32","early"),("swaphalf","early"),("swapany","early")]
for same in (False,True):
    if same:
        for k,v in list(p.KINDS.items()): p.KINDS[k]=v[:1]+(v[1],v[1])+v[3:]
    g=random.Random(5); rs={x:[] for x in pol}
    for _ in range(n):
        # what the reviewers' files are: pads and full blocks by turns; and blocks of any size
        style=g.randrange(3); m=g.randint(3,8*W)
        if style==0: v=[(round(g.uniform(1000,20000)),None,0) if g.random()<.5 else (0,g.choice(["text","cargo"]),1) for _ in range(m)]
        elif style==1: v=[p.rnd(g) for _ in range(m)]
        else:
            k=g.choice(["text","cargo","open"]); v=[(0,k,1) if g.random()<.7 else (0,k,g.uniform(.01,1)) for _ in range(m)]
        s=p.run(v,W,False,"own",False)
        for x in pol: rs[x].append(p.run(v,W,True,*x)/s-1)
    print("equal times" if same else "own times",W,"workers",n,"files")
    for x in pol:
        r=sorted(rs[x]); print(f"  {x[0]:9} late {x[1]!s:8}: above 5% {100*sum(q>.05 for q in r)/n:5.1f}%  mean {100*sum(r)/n:+.1f}%  highest {100*r[-1]:+.1f}%")
