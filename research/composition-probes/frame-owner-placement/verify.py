"""Exact differential driver, separately linked to the rlib under test."""
from pathlib import Path
from stage import inherited
from collections import Counter
import bz2
import hashlib
import random
import subprocess as sp
import sys

d=Path(sys.argv[1]).resolve()
arms=sys.argv[2:] or ["frame"]
s=(d/"drive.rs").read_text()
s=s.replace('["budget", "guarded"]', str(arms).replace("'",'"'))
assert s!=(d/"drive.rs").read_text()
(d/"verify.rs").write_text(s)
sp.run(["rustc","--edition=2021","-O",str(d/"verify.rs"),"--extern",
        "mibz2="+str(d/"build/libmibz2.rlib"),"-o",str(d/"verify")],check=True)
rng=random.Random(358129)
stats=Counter()
case=d/"test.bz2"

def exact(enc, widths=(3,), expect=None):
    case.write_bytes(enc)
    for width in widths:
        r=sp.check_output([d/"verify","exact",case,str(width)],text=True,timeout=20)
        lines=r.splitlines()
        assert len(lines)==len(arms)
        for name,line in zip(arms,lines):
            arm,route,*rest=line.split()
            assert arm==name
            result="err" if route=="error" else ("fallback" if route=="0" else "direct")
            if expect:assert result==expect,(len(enc),width,line)
            stats[(arm,result)]+=1

def member(n,level=1):
    return bz2.compress(rng.randbytes(n),compresslevel=level)

def tests():
    a=member(100000)
    b=member(200000,2)
    p=member(12,7)
    e=bz2.compress(b"")
    exact(a, [1,2,3,10,20], "direct")
    exact(p+a+e+b+a,[1,4,10], "direct")
    for i in range(1,10):
        exact(member(100000*i,i),[1,4],"direct")
    for k in (-200,-1,1,17,200,4097,20000):
        exact(a+member(100000+k),[2],"fallback")
    for z in (p, e, e*4, bz2.compress(b"x"*(1<<20)), bz2.compress(b"aabbccdd"*(1<<16))):
        exact(z,expect="fallback")
    for z in (b"",b"xyz",b"BZh9",b"BZh91AY&SY",b"1AY&SY"*18000, a+b"BZh0"):
        exact(z)
    good=p+a+b+a
    for n in [0,1,4,len(p),len(p)+2,len(p)+len(a),len(good)-1,len(good)-12]:
        exact(good[:n])
    for n in [10, len(p)+10, len(p)+len(a)+10,len(good)-2]:
        z=bytearray(good)
        z[n]^=1<<5
        exact(z,expect="err")
    for _ in range(160):
        z=bytearray(a)
        k=rng.randrange(len(z))
        if _%4==0:z[k:k+10]=b"BZh91AY&SY"
        elif _%4==1:del z[k:]
        elif _%4==2:z[k]^=1<<rng.randrange(8)
        else:z[k:k]=p
        exact(z,[1+_%4])
    print("seed=358129",sorted(stats.items()),flush=True)
    case.unlink()

if __name__=="__main__":
    tests()
