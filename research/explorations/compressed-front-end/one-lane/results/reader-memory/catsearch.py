import glob, os, random, subprocess, sys
D="/home/user/mibz2/target/cfe-one/readers/memory/"
pool=sorted(glob.glob(D+"pc/*.bz2"))+[D+f"in/plain-rnd255-1block-{l}.bz2" for l in (1,3,5,7,8,9)]+[D+"in/plain-rnd4-1block-9.bz2"]
import bz2
tiny=D+"pc/zz-tiny256-9.bz2"; open(tiny,"wb").write(bz2.compress(bytes(range(256)),9)); pool.append(tiny)
data={f:open(f,"rb").read() for f in pool}
R=random.Random(int(sys.argv[1])); N=int(sys.argv[2]); tmp=D+f"in/tmp-{sys.argv[1]}.bz2"
def score(fs):
    open(tmp,"wb").write(b"".join(data[f] for f in fs)); v=[]
    for p in ("stock","one"): v.append(int(subprocess.run([D+"bin/"+p,tmp,"1","1"],capture_output=True,text=True).stdout.split()[0]))
    return v[1]/v[0],v
best=[]
for i in range(N):
    if best and R.random()<.6:
        fs=list(R.choice(best[:5])[1]); k=R.randrange(3)
        if k==0 or len(fs)<2: fs.insert(R.randrange(len(fs)+1),R.choice(pool))
        elif k==1: fs.pop(R.randrange(len(fs)))
        else: fs[R.randrange(len(fs))]=R.choice(pool)
    else: fs=[R.choice(pool) for _ in range(R.randrange(1,5))]
    s,v=score(fs)
    best=sorted(best+[(s,tuple(fs),v)],key=lambda x:-x[0]); best=[b for j,b in enumerate(best) if b[1] not in [c[1] for c in best[:j]]][:12]
os.remove(tmp)
for s,fs,v in best: print(f"{100*(s-1):+.2f}% {v} "+" + ".join(os.path.basename(f)[:-4] for f in fs))
