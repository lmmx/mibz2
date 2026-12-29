"""Measure the independent lanes available before allocating short words."""
from pathlib import Path
import sys,struct
raw=Path(sys.argv[1]).read_bytes()
p=0
def get():
    global p
    x=struct.unpack_from('<I',raw,p)[0]
    p+=4
    return x
i=0
print('id,bits,codes,slot_cap,'+','.join('w'+str(i) for i in range(17))+',long')
while p<len(raw):
    m,root,bits,end,codes=(get() for _ in range(5))
    p+=4*m
    count=[0]*18
    for _ in range(codes):
        n=get()
        count[min(n,17)]+=1
        p+=n
    print(i,bits,codes,(1<<min(16,32-bits))//16,*count,sep=',')
    assert get()&0x3fffffff==96
    for _ in range(96):
        while get()!=65535:
            k=get()
            p+=2*k
    i+=1
assert i==117 and p==len(raw)
