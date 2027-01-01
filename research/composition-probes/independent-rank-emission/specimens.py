"""Fingerprint meaningful inputs by content. Ignore worker order and inactive scratch."""
from hashlib import sha256
import os
from pathlib import Path
import struct

S = Path(os.environ["S"])
def joined(b):
    m,root,bits,end,words,ls,nb,thick=struct.unpack_from("<8I",b)
    assert len(b)==32+4*m+17*words+ls+8*nb
    s=sha256(b[:32+4*m])
    # Edges and exact resolved labels, excluding unused slot bytes.
    codes={w>>bits for w in memoryview(b)[32:32+4*m].cast("I")}
    start=32+4*m
    for c in sorted(codes):
        length=b[start+c]
        at=start+words+16*c
        if length==255:
            a,z=struct.unpack_from("<II",b,at)
            assert a<=z<=ls
            data=b[start+17*words+a:start+17*words+z]
        else:
            assert length<=16
            data=b[at:at+length]
        s.update(struct.pack("<II",c,len(data)))
        s.update(data)
    s.update(b[start+17*words+ls:])
    return s.digest()

def rank(b):
    n,mass,retained,nodes,init,stop,limit,steps=struct.unpack_from("<8I",b)
    assert len(b)==32+32*nodes+stop
    s=sha256(b[:32])
    # Compare only nodes in the initial and final live chains.
    for base in (32,32+16*nodes):
        s.update(b[base:base+4])
        p=struct.unpack_from("<I",b,base)[0]>>16
        seen=0
        while p:
            assert seen<nodes and p<nodes
            at=base+16*p
            s.update(b[at:at+16])
            p=struct.unpack_from("<I",b,at)[0]>>16
            seen+=1
    s.update(b[-stop:])
    return s.digest()

for folder,count,fn in [("dump",232,joined),("dump-h06",136,joined),("tape-wiki",233,rank),("tape-h06",136,rank)]:
    values=sorted(fn(f.read_bytes()) for f in (S/folder).iterdir())
    assert len(values)==count
    print(folder,len(values),sha256(b"".join(values)).hexdigest(),flush=True)
