import subprocess as sp,random,os,sys
from pathlib import Path
rt,x,raw,t,n,seed,*arms=sys.argv[1:]
r=random.Random(int(seed))
children={}
spec={}
for a in arms:
    key,m=a.split(':')
    spec.setdefault(key,[]).append(m)
for lib in set(k.split('+')[0] for k in spec):
    d=Path(rt).resolve()/lib
    sp.run(['rustc','--edition','2021','-C','opt-level=3','-C','target-cpu=native','-C','codegen-units=1',*(['--cfg','stock']if lib=='stock'else ['--cfg','meter'] if lib in ('meter','deep') else []),str(Path('owned.rs').resolve()),'--extern','mibz2=libmibz2.rlib','-o','owned'],cwd=d,check=True)
try:
    for key,modes in spec.items():
        exe=Path(rt).resolve()/key.split('+')[0]/'owned'
        e=dict(os.environ)
        if '+' in key:e['GLIBC_TUNABLES']='glibc.malloc.hugetlb=1'
        child=sp.Popen([exe,x,raw,t,*modes],stdin=sp.PIPE,stdout=sp.PIPE,text=True,env=e)
        children[key]=child
        assert child.stdout.readline().strip()=='ok'
    for i in range(int(n)+1):
        r.shuffle(arms)
        for a in arms:
            k,m=a.split(':')
            c=children[k]
            print(m,file=c.stdin,flush=True)
            row=c.stdout.readline().split()
            assert len(row)==10 and row[0]==m
            if i: print(a,*row[1:],sep='\t',flush=True)
finally:
    for c in children.values():
        c.stdin.close()
        assert c.wait()==0
