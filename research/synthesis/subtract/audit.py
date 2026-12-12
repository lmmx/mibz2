import collections,csv,sys,subprocess
from pathlib import Path
w,d=map(Path,sys.argv[1:3])
allcases={}
for a in ('all','high'):
    child=subprocess.run([w/(a+'_check'),d/'wiki.bz2','verify',w/'seen'],check=True,capture_output=True,text=True)
    assert (w/'seen').read_bytes()==(d/'gold').read_bytes()
    work={};hits={};tours=0
    for l in child.stderr.splitlines():
        what,*args=l.split()
        assert what in ('sub','deliver','tour'),l
        if what=='tour':tours+=1;continue
        m,p,k,*etc=map(int,args)
        if what=='sub':
            assert (m,p) not in work and len(etc)==1
            work[m,p]=k,etc[0]
        else:
            assert (m,p) not in hits and not etc
            hits[m,p]=k
    assert tours==len(work)==len(hits)==233
    assert work.keys()==hits.keys()
    assert sum(m for m,_ in work)==26567581
    for (m,p),(lost,tags) in work.items():
        assert hits[m,p]+lost==m
        allcases.setdefault((m,p),{})[a]=(lost,tags)
out=csv.writer(sys.stdout,lineterminator='\n')
out.writerow(['m','mark','all_retired','all_anchors','high_retired','high_anchors'])
for (m,p),v in sorted(allcases.items()):
    out.writerow([m,p,*v['all'],*v['high']])
