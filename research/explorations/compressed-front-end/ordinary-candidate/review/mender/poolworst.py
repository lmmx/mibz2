import sys, poolsim as p
W,secs=int(sys.argv[1]),float(sys.argv[2])
for same in (True,False):
    if same:
        keep=dict(p.KINDS)
        for k,v in keep.items(): p.KINDS[k]=v[:1]+(v[1],v[1])+v[3:]
    else: p.KINDS.update(keep)
    for x in (("own",False),("swap32","early"),("swap8","early"),("swaphalf","early")):
        (r,v),n=p.search(*x,W,3,secs); print("equal" if same else "own  ","times",W,x,f"worst {100*r-100:+.1f}% in {n}",flush=True)
