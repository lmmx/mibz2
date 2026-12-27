from ex6 import *
import subprocess
R=random.Random(8)
a0=bz2.decompress(open('../best-w1-1.bz2','rb').read())[:824310]
A=bz2.compress(a0,9)
B=[bz2.compress(rnd(R,k,al)*r,3) for k,al,r in ((8700,250,1),(5900,250,2),(11000,200,1))]
S=[]
for nm,X in {'rnd200':rnd(R,898000,200),'rnd2':rnd(R,898000,2),'rnd30':rnd(R,898000,30),'none':b'','rnd4runs':b''.join(bytes([R.randrange(4)])*R.choice([1,1,2]) for _ in range(590000))}.items():
    for i,b in enumerate(B): 
        f=(bz2.compress(X,9) if X else b'')+A+b; p=f'/dev/shm/pl-{nm}-{i}.bz2'; open(p,'wb').write(f); S.append(p)
o=[subprocess.run(['../w/bin/peaks-'+m,'1','1',*S],capture_output=True,text=True).stdout.split('\n')[:-1] for m in ('stock','final')]
for x,y in zip(*o): p,q=int(x.split()[1]),int(y.split()[1]); print(x.split()[0],p,q,round(100*q/p-100,2))
