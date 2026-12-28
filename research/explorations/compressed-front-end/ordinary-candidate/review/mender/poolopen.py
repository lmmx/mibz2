
import random, sys, poolsim as p
W,n=int(sys.argv[1]),int(sys.argv[2])
g=random.Random(9); v=[]
for _ in range(n):
    m=g.randint(3,8*W); s=g.randrange(2)
    v.append([p.rnd(g) for _ in range(m)] if s else [(round(g.uniform(1000,20000)),None,0) if g.random()<.4 else (0,g.choice(["text","open","cargo","open"]),1) for _ in range(m)])
base=[p.run(x,W,False,"own",False) for x in v]
for o in (True,False):
    p.OPEN=o
    for pol in (("own",False),("swap32","early"),("swap8","early")):
        r=sorted(p.run(x,W,True,*pol)/b-1 for x,b in zip(v,base))
        print(W,"open shared" if o else "open own",pol,f"above 5% {100*sum(q>.05 for q in r)/n:.2f}% mean {100*sum(r)/n:+.1f}% highest {100*r[-1]:+.1f}%")
