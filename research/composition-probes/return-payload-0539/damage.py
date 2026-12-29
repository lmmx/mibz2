"""Recreate a deterministic damage panel. No interaction with held or external windows."""
import bz2,hashlib,itertools,random,re,struct,subprocess,sys
from pathlib import Path
w=Path(sys.argv[1])
r=random.Random(770534)
sources={}
def add(k,z):
    raw=bz2.decompress(z)
    assert subprocess.check_output(['lbzip2','-dc'],input=z)==raw
    sources[k]=(z,raw)
# Recover several actual Open blocks from the even byte stream.
s=''.join(f'{x:08b}' for x in (w/'train.bz2').read_bytes()[:650000])
marks=list(re.finditer(f'{0x314159265359:048b}|{0x177245385090:048b}',s))
for i,(a,b) in enumerate(zip(marks,marks[1:])):
    if a.group()[0:4]!='0011' or b.start()-a.start()<100000:continue
    bits=s[a.start():b.start()]+f'{0x177245385090:048b}'+s[a.end():a.end()+32]
    bits+='0'*(-len(bits)%8)
    add(f'open{i}',b'BZh9'+int(bits,2).to_bytes(len(bits)//8,'big'))
    if len(sources)==4:break
assert len(sources)==4
long=tuple(k for k in sources)
for name,b in [
    ('empty',b''),('same',b'W'*140000),('all',bytes(range(256))*600),
    ('near',b'\x00\xff\xfe\x00'*52000),
    ('periodic',b'aabbccaabbc'*14317),('pairs',bytes(r.randrange(2) for _ in range(152001))),
    ('random',r.randbytes(67823)),('digits',bytes(48+r.randrange(10) for _ in range(77311))),
    ('quartets',b''.join(bytes([i%256])*i for i in range(1,461))),
    ('limit',b''.join(bytes([i%5])*v for i,v in enumerate(itertools.islice(itertools.cycle([1,15,16,17,32,33,255,256,65536]),46))))]:
    add(name,bz2.compress(b,compresslevel=1+r.randrange(9)))
one=bytearray(Path('src/open/out_tail_tour/program/fixtures/runs-185k.bz2').read_bytes())
one[3]=ord('2')
add('late',bytes(one)*3)
add('mixed',b''.join(sources[k][0] for k in [long[1],'empty','same','digits','all','random',long[3]]))
panel=w/'damage.bin'
ref=w/'clean.bin'
hashes={}
with panel.open('xb') as f,ref.open('xb') as g:
    i=0
    print('id,source,mutation,z_bytes,sha256,reference_bytes')
    def put(name,why,z,expected=None):
        global i
        entry=struct.pack('<II',i,len(z))+z
        f.write(entry)
        if expected is not None:g.write(struct.pack('<II',i,len(expected))+expected)
        h=hashlib.sha256(z).hexdigest()
        hashes[h]=True
        print(i,name,why,len(z),h,-1 if expected is None else len(expected),sep=',')
        i+=1
    for name,(z,raw) in sources.items():
        put(name,'exact',z,raw)
        put(name,'duplicate',z*2,raw*2)
        put(name,'trailer',z+b'BZh9')
        for pos in sorted(set((0,1,2,3,4,5,6,8,10,14,20,27,len(z)//2,len(z)-1,len(z)-3,len(z)-8,len(z)-11))):
            if pos<len(z):put(name,f'cut_{pos}',z[:pos])
        if len(z)>25:
            # headers, stored block CRC, randomised bit and primary, table bits, combined CRC
            for p in [0,24,32,41,79,80,98,111,112,113,117,120,128,136,137,161,189,8*len(z)-10,8*len(z)-33,8*len(z)-1]:
                x=bytearray(z)
                x[p//8]^=128>>(p%8)
                put(name,f'bit_{p}',x)
        for t in range(64):
            j=r.randrange(len(z))
            v=r.randrange(256)
            x=bytearray(z)
            if t%4==0:x[j]^=1<<(v%8)
            if t%4==1:x[j]=v
            if t%4==2:x[j:j]=bytes([v])*2
            if t%4==3:del x[j:j+1+v%9]
            put(name,f'r{t}_{j}_{v}',x)
print('cases',i,'unique',len(hashes),'valid pairs',2*len(sources),file=sys.stderr)
