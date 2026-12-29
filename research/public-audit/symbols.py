"""Build actual files for two scope tests and a ten-bit explanation."""
from tiny import b,block,bytes_of,crc,mtf,last,PI,SQRT,stream
from pathlib import Path
import bz2,sys
import mibz2
root=Path(sys.argv[1])
root.mkdir(exist_ok=True)
def confirm(file,data,plain):
    assert bz2.decompress(data)==plain
    for threads in (1,4):
        assert mibz2.decompress(data,threads=threads)==plain
    (root/file).write_bytes(data)
# Unique letters. The first 128 are drawn from the tail of the alphabet,
# the remainder send 255-i back to i+1 so the stable matching is one cycle.
L=bytes(255-i if i<128 else (256-i)%128 for i in range(256))
assert len(set(L))==256
order=sorted(range(256),key=L.__getitem__)
x=0
plain=[]
for i in range(256):
    x=order[x]
    plain.append(L[x])
plain=bytes(plain)
assert last(plain)==(L,0)
h=mtf(L)
assert h[-1]==257 and h.count(256)>=128
data=stream([(plain,plain,9)])[0]
confirm('full.bz2',data,plain)
print('All distinct, mark 0, first eight L',list(L[:8]))
print('u16 bytes including EOB',2*len(h),'symbols before EOB',len(h)-1,'256s',h.count(256),'compact payload bytes',len(h)-1+4*h.count(256))
# Alphabet {a,b,c}, plus the two zero-run digits and the end. At length
# two assign 00, 01 and 10. At length three start at 2*(0+3)=6.
L,p=last(b'abc')
assert (L,p)==(b'cab',0)
h=mtf(L)
assert h==[3,2,3,4]
table='00010'+'0'*3+'100'+'0'
codes=['00','01','10','110','111']
body=''.join(codes[i] for i in h)
assert body=='11010110111'
print('abc: L',L,'Huffman',h,'bits',body,'window',body[:10],'after eight',body[8:])
used='0000001000000000'+'0111000000000000'
for count in (1,63,64,1023,1024):
    header=b(PI,48)+b(crc(b'abc'),32)+'0'+b(p,24)+used+'010'+b(count,15)
    prefix=b(int.from_bytes(b'BZh9'),32)+header+'0'*count+table*2
    wrapped=prefix+body+b(SQRT,48)+b(crc(b'abc'),32)
    confirm('abc'+str(count)+'.bz2',bytes_of(wrapped),b'abc')
    print(count,'declared selectors, first body bit',len(prefix),'end bit',len(prefix)+len(body))
print('CPython bz2 and 0.5.39 wheel decoding agree on all six. Surplus selectors here deliberately unused.')
