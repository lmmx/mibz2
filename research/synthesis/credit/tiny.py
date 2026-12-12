"""Selector and bit limits alone cannot guarantee a small delivered job."""
from pathlib import Path
import bz2,subprocess,sys,tempfile,hashlib

def bits(n,w):
    assert 0<=n<1<<w
    return f'{n:0{w}b}'

def crc(s):
    tab=[]
    for i in range(256):
        x=i<<24
        for _ in range(8):
            x=((x<<1)&0xffffffff)^(0x04c11db7 if x>>31 else 0)
        tab.append(x)
    x=0xffffffff
    for c in s:
        x=tab[(x>>24)^c]^((x<<8)&0xffffffff)
    return x^0xffffffff

def data(n,c):
    assert 0<n<=900000 and n%5==0
    raw=bytes([c])*((c+4)*(n//5))
    v=crc(raw)
    # Alphabet {c} so every BWT row and every count byte is c.
    # Complete canonical lengths [1,2,2] give 0, 10, 11.
    group=bits(1,5)+'0'+'100'+'0'
    magic=bits(int.from_bytes(b'BZh9','big'),32)
    s=(magic+bits(0x314159265359,48)+bits(v,32)+'0'+bits(0,24)+bits(1<<(15-c//16),16)
       +bits(1<<(15-c%16),16)+bits(2,3)+bits(1,15)+'0'+2*group)
    digits=0
    while n>0:
        n-=1
        s+=('0','10')[n&1]
        n//=2
        digits+=1
    s+='11'+bits(0x177245385090,48)+bits(v,32)
    s+='0'*(-len(s)%8)
    blob=int(s,2).to_bytes(len(s)//8,'big')
    assert bz2.decompress(blob)==raw
    return blob,raw,digits
with tempfile.TemporaryDirectory() as folder:
    t=Path(folder)
    for n in (10,640,1280,40960):
        blob,raw,d=data(n,251)
        assert len(raw)==n+250*(n//5)
        (t/'in').write_bytes(blob)
        for name in sys.argv[1:]:
            subprocess.run([name,t/'in','verify',t/'out'],check=True)
            assert (t/'out').read_bytes()==raw
        print(n,len(blob),d+1,len(raw),hashlib.sha256(blob).hexdigest())
