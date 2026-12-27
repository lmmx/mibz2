"""valid files, one worker: streams of blocks with claims, steps in the lengths and little content, moved towards the larger ratio"""
import sys, random, subprocess, bz2, os; sys.path.insert(0, __file__.rsplit("/",1)[0])
from bz import *
D="/home/user/mibz2/target/cfe-one/readers/memory/"
R=random.Random(int(sys.argv[1])); N=int(sys.argv[2]); tmp=D+f"in/tmpm-{sys.argv[1]}.bz2"
cache={}
def blk(p):
    kind,n,claim,pad=p
    if p not in cache:
        r=random.Random(n)
        d=b"a" if kind=="a" else (b"ab"*(n//2+1) if kind=="ab" else (bytes(r.randrange(250) for _ in range(n)) if kind=="rnd" else bytes(range(256))))
        s=block(d,claim=claim if claim and claim>=len(d)//25+2 else None,pad=pad); cache[p]=(s,d)
    return cache[p]
def one():
    return (R.choice(["a","a","a","ab","rnd","all"]),R.choice([10,300,3000,9000,30000]),R.choice([None,18002,18002,18002,2001,9000]),R.choice([0,0,70_000,300_000,600_000,860_000,863_800,864_800,865_600,866_400,900_000]))
def mut(f):
    f=[(l,list(b)) for l,b in f]; k=R.randrange(6); i=R.randrange(len(f)); l,b=f[i]
    if k==0: f[i]=(R.randrange(1,10),b)
    elif k==1: b.insert(R.randrange(len(b)+1),one())
    elif k==2 and len(b)>1: b.pop(R.randrange(len(b)))
    elif k==3: f.append((R.randrange(1,10),[one()]))
    elif k==4 and len(f)>1: f.pop(i)
    else:
        j=R.randrange(len(b)); x=list(b[j]); y=one(); q=R.randrange(4); x[q]=y[q]; b[j]=tuple(x)
    return f
def score(f):
    d=b"".join(stream(l,[blk(p)[0] for p in b]) for l,b in f); raw=b"".join(blk(p)[1] for l,b in f for p in b)
    assert bz2.decompress(d)==raw
    open(tmp,"wb").write(d); v=[]
    for p in ("stock","one"):
        o=subprocess.run([D+"bin/"+p,tmp,"1","1"],capture_output=True,text=True).stdout.split(None,3); v.append(int(o[0]))
    return v[1]/v[0],v
best=[]
for i in range(N):
    f=mut(R.choice(best[:6])[1]) if best and R.random()<.8 else [(R.randrange(1,10),[one()])]
    if len(f)>4 or any(len(b)>4 for l,b in f): continue
    s,v=score(f)
    if repr(f) not in [repr(b[1]) for b in best]: best=sorted(best+[(s,f,v)],key=lambda x:-x[0])[:10]
    if best[0][1] is f: open(D+f"in/best-w1-valid-{sys.argv[1]}.bz2","wb").write(open(tmp,"rb").read())
os.remove(tmp)
for s,f,v in best: print(f"{100*(s-1):+.2f}% {v} {f}")
