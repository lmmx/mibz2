"""Own generator of valid bzip2 files with blocks whose header claims more than the symbols use."""
import zlib, random, sys
TAB=[]
for i in range(256):
    c=i<<24
    for _ in range(8): c=((c<<1)^0x04C11DB7)&0xffffffff if c&0x80000000 else c<<1
    TAB.append(c)
def crc(d):
    c=0xffffffff
    for x in d: c=((c<<8)&0xffffffff)^TAB[(c>>24)^x]
    return c^0xffffffff
class W:
    def __init__(s): s.p=[]
    def put(s,v,n): s.p.append(format(v,'0%db'%n) if n else '')
    def bytes(s):
        b=''.join(s.p); b+='0'*(-len(b)%8)
        return int(b,2).to_bytes(len(b)//8,'big') if b else b''
def rle1(d):
    out=bytearray(); i=0
    while i<len(d):
        j=i
        while j<len(d) and d[j]==d[i] and j-i<259: j+=1
        r=j-i
        out+=bytes([d[i]])*min(r,4)
        if r>=4: out.append(r-4)
        i=j
    return bytes(out)
def bwt(d):
    # rotations by prefix doubling with numpy
    import numpy as np
    n=len(d); a=np.frombuffer(d,dtype=np.uint8).astype(np.int64); rank=a; k=1
    while True:
        key=rank*(n+256)+np.roll(rank,-k)
        idx=np.argsort(key,kind='stable'); s=key[idx]
        new=np.empty(n,dtype=np.int64); new[idx]=np.concatenate([[0],np.cumsum(s[1:]!=s[:-1])])
        rank=new
        if rank.max()==n-1 or k>=n: break
        k*=2
    import numpy
    L=a[(idx-1)%n].astype(np.uint8).tobytes()
    return L,int(np.where(idx==0)[0][0])
def mtf(L):
    al=sorted(set(L)); m=list(al); out=[]; i=0; n=len(L); z=0
    def flush(z):
        while z>0:
            if z&1: out.append(0); z=(z-1)//2
            else: out.append(1); z=(z-2)//2
    while i<n:
        c=L[i]; p=m.index(c)
        if p==0: 
            j=i
            while j<n and L[j]==c: j+=1
            z+=j-i; i=j; continue
        flush(z); z=0
        m.pop(p); m.insert(0,c); out.append(p+1); i+=1
    flush(z)
    out.append(len(al)+1)
    return al,out
def block(w,d,claim=None,pad=0,lens=None):
    """d: the bytes; claim: selectors claimed; pad: bits of up-down steps in the lengths"""
    c=crc(d); L,p=bwt(rle1(d)); al,s=mtf(L)
    return coded(w,c,p,al,s,claim,pad)
def coded(w,c,p,al,s,claim=None,pad=0,lens=None):
    n=len(al)+2; bits=max(1,(n-1).bit_length()); 
    if lens is None: lens=[bits]*n
    code=0; codes=[0]*n
    for l in range(1,21):
        for i in range(n):
            if lens[i]==l: codes[i]=code; code+=1
        code<<=1
    need=(len(s)+49)//50; claim=claim or need; assert claim>=need
    w.put(0x314159265359,48); w.put(c,32); w.put(0,1); w.put(p,24)
    g=0
    for h in range(16):
        g=g<<1|any(x>>4==h for x in al)
    w.put(g,16)
    for h in range(16):
        if g>>(15-h)&1: w.put(sum(1<<(15-(x&15)) for x in al if x>>4==h),16)
    w.put(2,3); w.put(claim,15); w.p.append('0'*claim)
    for t in range(2):
        w.put(lens[0],5); now=lens[0]
        up='1011' if lens[0]<20 else '1110'
        if t==0: w.p.append(up*(pad//4))
        for l in lens:
            while now<l: w.p.append('10'); now+=1
            while now>l: w.p.append('11'); now-=1
            w.p.append('0')
    w.p.append(''.join(format(codes[x],'0%db'%lens[x]) for x in s))
    return c
def stream(level,blocks):
    """blocks: functions of W that write a block and return its CRC"""
    w=W(); w.put(0x425a6830+level,32); t=0
    for b in blocks:
        c=b(w); t=((t<<1|t>>31)&0xffffffff)^c
    w.put(0x177245385090,48); w.put(t,32)
    return w.bytes()
EMPTY=lambda level=9: stream(level,[])
def periodic(rows,u,seed,al=8):
    r=random.Random(seed); 
    base=[]
    while len(base)<u:
        x=r.randrange(al)+97
        if not base or base[-1]!=x: base.append(x)
    b=bytes(base); 
    while b[0]==b[-1]: b=b[:-1]+bytes([97+r.randrange(al)])
    d=(b*(rows//len(b)+1))[:rows-6]+b'ZYXWVU'
    return d
