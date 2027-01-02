import bz2,random,os
S='/tmp/claude-0/s/453378708451/scratchpad/'; D=S+'wave3/safety/d/'; os.makedirs(D,exist_ok=True)
random.seed(7)
wiki=b''.join(open(S+f'tr/w{i}.raw','rb').read() for i in range(4))
text=bz2.decompress(open('/home/user/mibz2/research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2','rb').read())
rnd=random.randbytes(1_200_000)
def w(n,b): open(D+n,'wb').write(b); print(n,len(b))
def C(b,l=9): return bz2.compress(b,l)
# doubling: wiki text where some bytes become runs of 259: RLE1 more than doubles the block, few literals
def dbl(src,every,n):
    out=bytearray(); i=0
    while len(out)<n:
        k=random.randrange(1,2*every); out+=src[i:i+k]; i+=k; out+=bytes([src[i]])*259
    return bytes(out)
w('double.bz2',C(dbl(wiki,90,40_000_000)))
w('double-in-wiki.bz2',C(wiki[:4_000_000])+C(dbl(wiki,90,4_000_000))+C(wiki[4_000_000:9_000_000]))
# last run unfinished, small tails
parts=[]
for i in range(60):
    k=random.randrange(8); l=random.randrange(1,10); n=random.choice([0,1,5,200,30_000,64_000,70_000,150_000,1_000_000])
    a=random.randrange(len(wiki)-1_100_000); src=[wiki[a:a+n],text[:n],rnd[:n],b'\0'*n,b'ab'*(n//2),bytes(range(256))*(n//256),(wiki[a:a+n//2]+text[:n//2]),dbl(wiki[a:],120,n)][k]
    parts.append(C(src,l))
w('mixed.bz2',b''.join(parts))
w('levels.bz2',b''.join(C(wiki[i*2_000_000:(i+1)*2_000_000],9-i%9) for i in range(9)))
w('levels-up.bz2',b''.join(C(wiki[i*2_000_000:(i+1)*2_000_000],1+i%9) for i in range(9)))
w('zeros.bz2',C(b'\0'*400_000_000))
