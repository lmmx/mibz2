"""Generate accepted and declined inputs, check exact pool behaviour on altered payloads."""
import bz2, hashlib, os, random, subprocess, sys
from pathlib import Path
w=Path(sys.argv[1]);u=Path(sys.argv[2])
rng=random.Random(33871)
arms=['tour_sk','raw_sk','cursor_sk','ordinal_sk','chron_sk']
def test(blob,raw=None,check=False):
    (w/'candidate').write_bytes(blob)
    k=0
    for i,arm in enumerate(arms+(['ordinal_check','chron_check'] if check else [])):
        p=subprocess.run([(u if arm.endswith('_check') else w)/arm,w/'candidate','verify',w/'verify'],capture_output=True,timeout=15)
        out=p.stdout
        assert p.returncode in (0,3)
        log=p.stderr.splitlines()
        assert not log or (arm.endswith('_check') and all(s.split()[0] in (b'tour',b'admit',b'sub',b'deliver',b'serial') for s in log)),(arm,log[:10])
        if arm.endswith('_check'):
            used=sum(s.startswith(b'sub ') for s in log)
            if k:assert k==used
            k=used
        if p.returncode==0:out=(w/'verify').read_bytes()
        if raw is not None:assert p.returncode==0 and out==raw
        if i==0:r=(p.returncode,out)
        assert r==(p.returncode,out),arm
    return r[0],k
valid=[]
for a in [5,18,54,89]:
    base=bytes(range(32,32+a))
    for n in (0,2,5,9):
        raw=bytearray()
        while len(raw)<877120:
            raw+=b'{"subject":"this is a record about '
            raw+=bytes(rng.choices(base,k=n))
            raw+=b'","predicate":"'
            raw+=str(rng.randrange(1024)).encode()
            raw+=b'","periods":["aabbccddee","XXX'+b'a'*rng.choice([0,1,3,4,6,71,255])+b'"]}\n'
        x=bz2.compress(raw[:877120])
        _,k=test(x,raw[:877120],True)
        print('case',a,n,len(x),'active',k)
        if k:valid.append(x)
assert valid
counts=[0,0]
for r in range(224):
    c=bytearray(rng.choice(valid))
    j=rng.randrange(40,len(c)-16)
    if r%4==3:c=c[:j]
    else:c[j]^=1<<rng.randrange(8)
    counts[test(c)[0]//3]+=1
print('altered on active stream',sum(counts),'success',counts[0],'errors',counts[1])
