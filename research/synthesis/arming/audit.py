import csv,sys,subprocess
from pathlib import Path
w,d=map(Path,sys.argv[1:3])
out=csv.writer(sys.stdout,lineterminator='\n')
out.writerow(['arm','m','mark','starts','packets','issued','capacity','table'])
baseline={}
for a in ('tape','late'):
    child=subprocess.run([w/(a+'_check'),d/'wiki.bz2','verify',w/'seen'],check=True,capture_output=True,text=True)
    assert (w/'seen').read_bytes()==(d/'gold').read_bytes()
    work={}
    for l in child.stderr.splitlines():
        what,*args=l.split()
        assert what=='packet',l
        m,p,n,k,h,q,t=map(int,args)
        assert (m,p) not in work
        assert h>=k and m>=k and m<=4*k and n>=8
        work[m,p]=n,k,h,q,t
        assert baseline.setdefault((m,p),(n,k,h))==(n,k,h)
    assert len(work)==233 and sum(m for m,_ in work)==26567581
    for (m,p),v in sorted(work.items()):out.writerow([a,m,p,*v])
