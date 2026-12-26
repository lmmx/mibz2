"""cut.py DUMP OUT i j k: the capture's blocks i j k alone"""
import struct,sys
d=open(sys.argv[1],'rb').read(); want=[int(x) for x in sys.argv[3:]]
i=0;k=0;out={}
TS=4*1024+2*1024+4*23*2+2*258+256+4+1+4+2
while i<len(d):
    a=i; assert d[i:i+4]==b'HLC1'; i+=4
    n=struct.unpack_from('<I',d,i)[0]; i+=4+3*n
    used=d[i]; i+=1
    i+=bin(used).count('1')*TS
    i+=12
    ol,du=struct.unpack_from('<QQ',d,i); i+=16+du+20+1
    if k in want: out[k]=d[a:i]
    k+=1
print(k,'blocks')
open(sys.argv[2],'wb').write(b''.join(out[x] for x in want))
