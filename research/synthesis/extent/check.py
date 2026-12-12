"""Construct the two streams from the witness. Check both with libbzip2."""
from pathlib import Path
import bz2
import hashlib
import sys
import subprocess

ABC=bytes([0,3,7,17,63,127])
P=434
CRC=394200706
PLANS=(3629354,3504075)
LEFT=bytes([210,189,82,171,102,221])
RIGHT=bytes([141,91,171,203,57,181])
TILES=(bytes([214]*9),bytes([214,214,218,218,218,218,218,218,214]))


def bits(x, k):
    assert 0<=x<1<<k
    return format(x,f"0{k}b")


def bitstring(w):
    return ''.join(bits(x,8) for x in w)


def data(w):
    w+='0'*(-len(w)%8)
    return bytes(int(w[i:i+8],2) for i in range(0,len(w),8))


def header():
    # One block. Two canonical tables, each of eight length-three symbols.
    mask={x//16 for x in ABC}
    table=bits(3,5)+'0'*8
    return (bitstring(b'BZh1')+bits(0x314159265359,48)+bits(CRC,32)+'0'+bits(P,24)
            +''.join(str(int(j in mask)) for j in range(16))
            +''.join(str(int(x in ABC)) for j in sorted(mask) for x in range(16*j,16*j+16))
            +bits(2,3)+bits(12,15)+'0'*12+table*2)


def observation(payload,initial):
    pending=initial
    events=[]
    for i,b in enumerate(payload):
        pending+=b
        if len(pending)==3:
            u=int(pending,2)
            events.append((i+1,u if u in (0,1,7) else 2))
            pending=''
    return tuple(events),pending


def mtf(s):
    seq=list(ABC);col=bytearray()
    for i in range(0,len(s),3):
        u=int(s[i:i+3],2)
        assert 2<=u<=6
        a=seq.pop(u-1);seq.insert(0,a)
        col.append(a)
    return bytes(col),tuple(ABC.index(x) for x in seq)


def inverse(col):
    order=sorted(range(len(col)),key=col.__getitem__)
    path=[]
    x=P
    while not path or x!=P:
        path.append(x)
        assert len(path)<=len(col)
        x=order[x]
    assert len(path)==len(col)
    raw=bytes(col[order[i]] for i in path)
    # Independent forward cyclic BWT, including the primary.
    rot=sorted(range(len(col)),key=lambda j:raw[j:]+raw[:j])
    assert rot.index(0)==P and bytes(raw[j-1] for j in rot)==col
    return path,raw


def expand(raw,path):
    out=bytearray();last=None;k=0;counts=[]
    for j,a in enumerate(raw):
        if k==4:
            counts.append((j,path[j],len(out),last,a))
            out+=bytes([last])*a
            last=None;k=0
        else:
            k=k+1 if last==a else 1;last=a
            out.append(a)
    assert k!=4
    return bytes(out),counts


def crc(s):
    x=0xffffffff
    for b in s:
        x^=b<<24
        for j in range(8):
            x=(x<<1)^(0x04c11db7 if x&0x80000000 else 0)
            x&=0xffffffff
    return x^0xffffffff


def run(folder):
    def effects(x):
        return ((x&1), x.bit_count(),
                tuple(observation(bits(x,8),bits(v,n) if n else '')
                      for n in range(3) for v in range(1<<n)))
    def summary(t):
        col,ex=mtf(bitstring(t))
        return tuple(col.count(x) for x in ABC),ex
    assert effects(214)==effects(218)
    assert summary(TILES[0])==summary(TILES[1])
    print("common aligned observation",effects(214))
    print("tile histogram and exit ranks",summary(TILES[0]))
    print("payload origin",len(header()),"primary",P,"crc",hex(CRC))
    records=[]
    blocks=[]
    for label,plan in zip(('a','b'),PLANS):
        body=LEFT+b''.join(TILES[plan>>i&1] for i in range(23))+RIGHT
        s=bitstring(body)
        assert len(s)==3*584 and (len(s)//3+1+49)//50==12
        payload=s+'111'
        stream=data(header()+payload+bits(0x177245385090,48)+bits(CRC,32))
        col,exit_order=mtf(s)
        path,raw=inverse(col)
        result,c=expand(raw,path)
        assert crc(result)==CRC
        assert bz2.decompress(stream)==result
        assert subprocess.check_output(['bzip2','-dc'],input=stream)==result
        hist=tuple(col.count(x) for x in ABC)
        assert hist==(146,143,50,144,51,50) and exit_order==(3,5,2,0,4,1)
        print(label,plan,len(stream),hashlib.sha256(stream).hexdigest())
        print("histogram",hist,"exit order",exit_order,"raw",len(raw),"expanded",len(result))
        print("counts (raw index, row, expanded index, repeated, value)",c)
        print("output",hashlib.sha256(result).hexdigest())
        if folder:
            (folder/(label+'.bz2')).write_bytes(stream)
            (folder/(label+'.raw')).write_bytes(result)
        records.append((body,len(result),c))
        blocks.append((header()[32:]+payload,result))
    a,b=records
    assert len(a[0])==len(b[0])
    assert all(effects(x)==effects(y) for x,y in zip(a[0],b[0]))
    assert a[1:2]==(872,) and b[1:2]==(813,) and len(a[2])==9 and len(b[2])==8
    print("different aligned bytes",sum(x!=y for x,y in zip(a[0],b[0])))
    # Bundle arbitrary AB or BA pairs under ONE stream header.
    # All words of this family have the same compressed and expanded sizes.
    combined=0
    for _ in range(12):
        combined=(((combined<<1)|(combined>>31))&0xffffffff)^CRC
    boundaries=set()
    for pattern in range(64):
        letters=[(pattern>>i&1)^j for i in range(6) for j in range(2)]
        stream=data(bitstring(b'BZh1')+''.join(blocks[t][0] for t in letters)+bits(0x177245385090,48)+bits(combined,32))
        output=b''.join(blocks[t][1] for t in letters)
        assert len(output)==6*(872+813)
        assert bz2.decompress(stream)==output
        cuts=tuple((872+813)*i+len(blocks[t][1]) for i,t in enumerate(letters[::2]))
        boundaries.add(cuts)
    assert len(boundaries)==64
    print("one 12-block stream, bytes",len(stream),"expanded",len(output),"vectors",len(boundaries),"combined",hex(combined))
    if folder:assert bz2.decompress((folder/'a.bz2').read_bytes()+(folder/'b.bz2').read_bytes())==(folder/'a.raw').read_bytes()+(folder/'b.raw').read_bytes()


if __name__=='__main__':
    run(Path(sys.argv[1]) if len(sys.argv)>1 else None)
