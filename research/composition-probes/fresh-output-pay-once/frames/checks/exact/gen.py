import bz2,random,os
S='/tmp/claude-0/s/453378708451/scratchpad/'; D=S+'check/exact/d/'
random.seed(12345)
wiki=open(S+'tr/w0.raw','rb').read()+open(S+'tr/w1.raw','rb').read()
def w(n,b): open(D+n+'.bz2','wb').write(b); print(n,len(b))
C=bz2.compress
wd=lambda n: wiki[(a:=random.randrange(len(wiki)-n)):a+n]
# level 1 & 2..9 wiki: fp's front has no scratch-size condition
for l in range(1,10): w(f'wiki-l{l}',C(wd(1_500_000),l))
# block just at 65536 +- symbols, each level, final blocks of many sizes
w('edge-65536',b''.join(C(wd(n),l) for l in (1,9) for n in (65_530,65_535,65_536,65_537,65_600,66_000,70_000,80_000,99_980,99_981,99_982,100_000,131_072)))
# exact periods: several cycles of the last-first map
per=b''
for p in (1000,3333,9999,30000,65536,100_000,150_000,300_000):
    u=wd(p)
    for n in (2,3,6): per+=C((u*n)[:899_000] if p*n>899_000 else u*n,9)
w('period-wiki',per)
per=b''
for p in (1,2,3,5,7,16,64,97,255,1000,4096,33_327):
    u=bytes(random.choices(b'abcde',k=p))
    for n in (99_981,300_000//p*p,899_981//p*p): per+=C(u*(n//p+1) if n<100_000 else (u*(n//p)),1 if n<100_000 else 9)
w('period-small',per)
# four-runs: every count byte, runs adjacent, count equal to letter, at block starts and ends
def runs(n,letters,dens,ls):
    o=bytearray(); 
    while len(o)<n:
        o+=wd(random.randrange(1,dens)); o+=bytes([random.choice(letters)])*random.choice(ls)
    return bytes(o[:n])
w('runs4',C(runs(4_000_000,b' \n0"',2000,[4,4,5,6,8,9,255,259,260]),9))
w('runs-count-letter',C(runs(3_000_000,bytes(range(0,12)),3000,[4+x for x in range(0,12)]+[3,4]),9))
w('runs-dense',C(runs(4_000_000,b' \0\1',150,[4,5,7,36]),9))
w('runs-few',C(runs(6_000_000,b'aexyz01',20000,[4,5,12,40,259,1000]),9))
w('runs-huge',C(runs(30_000_000,b'a \0',3000,[20000,259*30,259*31+3,50_000]),9))
w('runs-start',b''.join(C(b'z'*k+wd(400_000)+b'q'*j,9) for k in (3,4,5,6,8,259,263) for j in (0,3,4,5,259)))
# expansion of the compressed text: repeated long texts with point edits: long words, few literals
def rep(u,n,e):
    o=bytearray((u*(n//len(u)+1))[:n])
    for _ in range(e): o[random.randrange(n)]=random.randrange(256)
    return bytes(o)
w('long-words',b''.join(C(rep(wd(p),1_700_000,e),9) for p in (500,3000,20_000,60_000,120_000) for e in (0,5,100,3000,20_000)))
w('long-words-l1',b''.join(C(rep(wd(p),400_000,e),1) for p in (500,3000,20_000) for e in (0,5,100,3000)))
rb=random.randbytes
w('long-words-rand',b''.join(C(rep(rb(p),1_700_000,e),9) for p in (2000,30_000,70_000,140_000) for e in (0,10,1000,10_000)))
# low entropy
def fib(n):
    a,b=b'a',b'ab'
    while len(b)<n:a,b=b,b+a
    return b[:n]
def thue(n):
    s=b'\0'
    while len(s)<n: s+=bytes(1-x for x in s)
    return s[:n]
w('fib-thue',b''.join(C(x(n),l) for x in(fib,thue) for n,l in((99_000,1),(300_000,3),(899_000,9),(1_800_000,9))))
w('markov',b''.join(C(bytes(random.choices(b'ab',weights=(k,1),k=900_000)),9) for k in (3,6,12,25,60,200)))
# structured text near the literal bound (16%)
def recs(n,k):
    o=bytearray(); i=random.randrange(10**8)
    while len(o)<n:
        i+=random.randrange(1,k); o+=b'{"id":"Q%d","type":"item","labels":{"en":{"language":"en","value":"n%d"}},"rank":"normal"},\n'%(i,i%977)
    return bytes(o[:n])
w('recs',b''.join(C(recs(1_800_000,k),l) for k in (2,100,10**6) for l in (1,4,9)))
def recs2(n,p):
    o=bytearray()
    while len(o)<n: o+=b'<row a="000" b="constant padding text here" c="none"/>\n'*random.randrange(1,4) + rb(p)
    return bytes(o[:n])
w('recs-lit',b''.join(C(recs2(900_000,p),9) for p in (2,4,8,12,16,24,40)))
w('tiny',b''.join(C(x,l) for l in (1,9) for x in (b'',b'a',b'aaaa',b'aaaaa',b'ab'*3,wd(100),b'\0'*300,b'')))
w('empty',C(b''))
w('many-small',b''.join(C(wd(random.choice([0,1,50,3000,66_000,90_000])),random.randrange(1,10)) for _ in range(120)))
w('mixed',b''.join(C(random.choice([wd,rb,lambda n:b'\0'*n,lambda n:rep(wd(5000),n,30),lambda n:recs(n,50)])(random.choice([70_000,120_000,500_000,900_000,1_300_000])),random.randrange(1,10)) for _ in range(40)))
w('zeros',C(b'\0'*60_000_000))
