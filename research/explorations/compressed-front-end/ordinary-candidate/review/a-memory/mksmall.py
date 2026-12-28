import bz2
C="/home/user/mibz2/corpora/"
def head(f,n,skip=0):
    d=bz2.BZ2File(C+f); d.read(skip); return d.read(n)
src={"text":head("other/text.bz2",4_000_000),"cargo":head("other/cargo.bz2",4_000_000,8_000_000),"rustc":head("other/rustc.bz2",4_000_000,40_000_000),"wiki":head("wikidata.bz2",4_000_000)}
for k,d in src.items():
    for n in (20000,45000,60000,64000,80000,100000,200000,400000,900000,2000000,4000000):
        for l in (1,5,9):
            if l<9 and n<=l*100000 and l!=1: continue
            open(f"small/{k}-{n}-l{l}.bz2","wb").write(bz2.compress(d[:n],l))
    # many small streams joined
    for n in (45000,60000,64000,99000):
        open(f"small/{k}-joined-{n}.bz2","wb").write(b"".join(bz2.compress(d[i*n:i*n+n],1) for i in range(min(40,len(d)//n))))
        open(f"small/{k}-joined9-{n}.bz2","wb").write(b"".join(bz2.compress(d[i*n:i*n+n],9) for i in range(min(40,len(d)//n))))
