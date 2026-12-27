"""split.py's way over random files at several workers with every thread made to wait: medians of 5, stock against again and final"""
import re
src=open('fuzz.py').read(); src=src[:src.index('best=0; n=0')]
exec(src)
from statistics import median as md
W=sys.argv[3]; env={**os.environ,'OVERLAP':'2'}; res=[]
fs=[]
while time.time()-T0<secs/3 and len(fs)<40:
    f=b''
    for s in range(R.choice([2,4,6,9])):
        i=R.randrange(len(lib)); l,b=lib[i]; bb=[b]*R.choice([1,1,2,4])
        if R.random()<.4 and parse(b)['sels']<l*2000: bb=[claim(b,l*2000)]*len(bb)
        f+=stream(bb,l)
        if R.random()<.4: f+=EMPTY()*R.choice([600,8300])
    p=f'/dev/shm/m{seed}-{len(fs)}.bz2'; open(p,'wb').write(f); fs.append(p)
g={}
while time.time()-T0<secs:
    for m in ('stock','again','final'):
        for x,l in zip(fs,subprocess.run(['../w/bin/peaks-'+m,W,'1',*fs],env=env,capture_output=True,text=True).stdout.split('\n')): g.setdefault((x,m),[]).append(int(l.split()[1]))
k=len(g[fs[0],'final'])
rows=sorted(((100*md(g[x,'final'])/md(g[x,'stock'])-100,100*max(g[x,'final'])/max(g[x,'stock'])-100,100*md(g[x,'again'])/md(g[x,'stock'])-100,100*max(g[x,'again'])/max(g[x,'stock'])-100,md(g[x,'stock']),x) for x in fs),reverse=True)
print(W,'workers',len(fs),'files',k,'runs'); 
for r in rows[:5]: print(*[round(v,2) if not isinstance(v,str) else v for v in r])
os.system(f'cp {rows[0][-1]} ../multi-w{W}-{seed}.bz2')
