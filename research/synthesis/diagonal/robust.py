"""Differential local tests for complete archived pool binaries, outside timing."""
import bz2
import hashlib
import itertools
import pathlib
import random
import subprocess
import sys
import tempfile

arms = [pathlib.Path(x).resolve() for x in sys.argv[1:]]
assert len(arms) >= 2
rng = random.Random(12938)
def valid():
    yield b''
    yield bytes(range(256))*64
    for n in [3,4,5,254,255,256,259,260,512,65536,1500000]:
        yield b'\x00'*n+b'\xff'*n
    yield b'xabc'*240000
    yield (b'aaaa\x00'+b'\xff'*259+b'b'*5)*2200
    for a in [3,7,19,256]:
        yield bytes(rng.choices(range(a),k=193137))
    for run in [1,2,3,4,5,255,259,1024,8192]:
        out=bytearray()
        for i in range(4000):
            out.extend(b'here is a repeated string at the start of a record, ')
            out.extend(rng.randbytes(7))
            if i%17==0:out.extend(bytes([rng.randrange(256)])*run)
        yield bytes(out)
    for amount in [0,1,3,9,21,34,55,89,144]:
        out=bytearray()
        for i in range(11000):
            out.extend(b'{"outer":{"value":"');out.extend(str(i).encode());out.extend(b'","name":"')
            out.extend(rng.randbytes(amount));out.extend(b'"}}\n')
        yield bytes(out)
def compare(w,data,gold=None):
    src=w/'sample'
    src.write_bytes(data)
    expected=None
    for i,arm in enumerate(arms):
        dest=w/'out'
        dest.unlink(missing_ok=True)
        r=subprocess.run([arm,src,'verify',dest],capture_output=True,timeout=30)
        assert r.returncode in [0,3], (arm,r.returncode,r.stdout,r.stderr[:500])
        assert not r.stderr,(arm,r.stderr[:500])
        if r.returncode==0:
            got=dest.read_bytes()
            value=(0,hashlib.sha256(got).hexdigest())
            if gold is not None: assert got==gold,(arm,len(got))
        else:
            assert gold is None
            value=(3,r.stdout)
        if not i:expected=value
        assert value==expected,(arm,expected,value)
    return expected[0]
def mutations(v):
    for i in [0,1,2,3,4,8,15,27,len(v)//2,len(v)-2,len(v)-1]:
        yield v[:i]
    for i in [0,3,5,13,15,len(v)-1,len(v)-4,len(v)-10,*[rng.randrange(len(v)) for _ in range(56)]]:
        w=bytearray(v);w[i]^=1<<rng.randrange(8)
        yield w
with tempfile.TemporaryDirectory() as tmp:
    w=pathlib.Path(tmp)
    cases=list(valid())
    streams=[bz2.compress(b,compresslevel=[1,2,9,9][i%4]) for i,b in enumerate(cases)]
    for s,b in zip(streams,cases):compare(w,s,b)
    compare(w,b''.join(streams),b''.join(cases))
    print('valid',len(cases),'plus concatenation, flat bytes',sum(map(len,cases)))
    counts={0:0,3:0}
    for v in [streams[16],streams[-9],streams[-5]]:
        for x in mutations(v):
            counts[compare(w,x)]+=1
    print('altered',sum(counts.values()),'success',counts[0],'error',counts[3])
    print('identical bytes or identical error display across',len(arms),'binaries')
