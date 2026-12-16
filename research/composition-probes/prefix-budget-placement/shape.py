"""Count candidate extents, without running the decoder, including unaligned magic."""
from pathlib import Path
import sys, statistics, collections
def find(data):
    m=0x314159265359
    out=[]
    for p in range(8):
        b=(m<<(8-p)).to_bytes(7,'big')
        mid=b[1:6]
        i=0
        while (i:=data.find(mid,i+1))>=0:
            if int.from_bytes(data[i-1:i+6],'big')>>(8-p)&((1<<48)-1)==m:
                out.append((i-1)*8+p)
    return sorted(out)
def report(path):
    data=path.read_bytes()
    bits=find(data)
    def header(b):
        i=b//8
        return b%8==0 and i>=4 and data[i-4:i-1]==b'BZh' and 49<=data[i-1]<=57
    rows=[]
    level=9
    for b,e in zip(bits,bits[1:]+[len(data)*8]):
        if header(b):level=data[b//8-1]-48
        rows.append((level,(e-b+7)//8,header(e) or e==len(data)*8))
    print(path.name,len(data),len(bits),sum(header(x) for x in bits),"headers")
    for t in (True,False):
        lengths=[w for l,w,end in rows if end==t]
        if lengths:
            print("  last",t,"count",len(lengths),"min/median/max",min(lengths),statistics.median(lengths),max(lengths),
                  "level",collections.Counter(l for l,w,end in rows if end==t))
    print(" nominal",sum(l*100000 for l,w,t in rows),"level plus 4x tails",sum(min(l*100000,4*w) if t else l*100000 for l,w,t in rows))
for p in sys.argv[1:]:report(Path(p))
