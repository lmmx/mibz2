"""bit-level helpers: take bzip2's own blocks apart and put them together with other headers"""
import bz2
BM=0x314159265359; EM=0x177245385090
EMPTY=lambda l=9: b'BZh%d'%l+EM.to_bytes(6,'big')+b'\0\0\0\0'
def bits(b): return bin(int.from_bytes(b'\1'+b,'big'))[3:]
def tobytes(s):
    s+='0'*(-len(s)%8)
    return int('1'+s,2).to_bytes(len(s)//8+1,'big')[1:]
class R:
    def __init__(s,b): s.b=b; s.p=0
    def g(s,n): v=int(s.b[s.p:s.p+n],2); s.p+=n; return v
def blocks(z):
    """the blocks of a single stream: list of (crc, bits after the magic), level, combined"""
    b=bits(z); m=format(BM,'048b'); e=format(EM,'048b')
    lvl=z[3]-48; at=[32]
    while True:
        k=b.find(m,at[-1]+48)
        if k<0: break
        at.append(k)
    end=b.rfind(e)
    at.append(end)
    return [b[x:y] for x,y in zip(at,at[1:])],lvl,b[end:end+80]
def parse(b):
    r=R(b); d={}
    assert r.g(48)==BM
    d['crc']=r.g(32); d['rand']=r.g(1); d['orig']=r.g(24)
    p=r.p; big=r.g(16)
    for i in range(16):
        if big>>(15-i)&1: r.g(16)
    d['map']=b[p:r.p]; d['n']=sum(bin(int(d['map'][16+16*k:32+16*k],2)).count('1') for k in range(bin(big).count('1')))
    d['tables']=r.g(3); d['sels']=r.g(15)
    p=r.p
    for i in range(d['sels']):
        while r.g(1): pass
    d['sel']=b[p:r.p]
    p=r.p; d['len']=[]
    for t in range(d['tables']):
        q=r.p; r.g(5)
        for s in range(d['n']+2):
            while r.g(1): r.g(1)
        d['len'].append(b[q:r.p])
    d['syms']=b[r.p:]
    return d
def emit(d):
    return format(BM,'048b')+format(d['crc'],'032b')+str(d['rand'])+format(d['orig'],'024b')+d['map']+format(d['tables'],'03b')+format(d['sels'],'015b')+d['sel']+''.join(d['len'])+d['syms']
def claim(b,sels):
    """the same block with so many selectors"""
    d=parse(b); k=sels-d['sels']; assert k>=0
    d['sel']+='0'*k; d['sels']=sels
    return emit(d)
def stream(bs,l):
    c=0
    for b in bs:
        c=((c<<1|c>>31)&0xffffffff)^int(b[48:80],2)
    return tobytes(bits(b'BZh%d'%l)+''.join(bs)+format(EM,'048b')+format(c,'032b'))
def pad(b,pairs):
    """the same block with so many steps up and down before its first code length"""
    d=parse(b); t=d['len'][0]; assert int(t[:5],2)<20
    d['len'][0]=t[:5]+'1011'*pairs+t[5:]
    return emit(d)
