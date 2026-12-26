import bz2,random
S='/tmp/claude-0/s/453378708451/scratchpad/'; D=S+'check/exact/c/'
random.seed(99)
wiki=open(S+'tr/w1.raw','rb').read()
def w(n,b): open(D+n+'.bz2','wb').write(b); print(n,len(b))
C=bz2.compress
wd=lambda n: wiki[(a:=random.randrange(len(wiki)-n)):a+n]
def runs(n,letters,dens,ls):
    o=bytearray()
    while len(o)<n: o+=wd(random.randrange(1,dens)); o+=bytes([random.choice(letters)])*random.choice(ls)
    return bytes(o[:n])
w('w1',C(wd(99_000),1)); w('w1b',C(wd(300_000),1)); w('w9',C(wd(400_000),9)); w('w9f',C(wd(890_000),9))
w('r300',C(runs(110_000,b'a0 ',600,[4,5,8,20,50]),1))
w('r2000',C(runs(120_000,b'a0 \4\1',4000,[4,5,8,9,20,50]),1))
w('r2000-9',C(runs(600_000,b'a0 \4\1',4000,[4,5,8,9,20,50]),9))
w('r100',C(runs(130_000,b'a0 ',250,[4]),1))
w('p30k',C(wd(30_000)*6,2)); w('p33k',C(wd(33_327)*3,1)); w('p1000',C(wd(1000)*90,1))
w('few',C(runs(99_000,b'ab',30_000,[4,5]),1))
