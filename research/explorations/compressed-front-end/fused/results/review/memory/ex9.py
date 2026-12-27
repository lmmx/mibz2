from ex6 import *
import subprocess,time,os
seed=int(sys.argv[1]); R=random.Random(seed); T0=time.time(); best=None; n=0
def rle_rows(A):
    rows=0;i=0
    import itertools
    for c,g in itertools.groupby(A):
        k=sum(1 for _ in g)
        while k>=4: t=min(k,255); rows+=5; k-=t
        rows+=k
    return rows
def gen(R):
    q=R.choice([1,2,3,4,6]); l=R.choice([20,40,60,100,200,300]); al=R.choice([30,60,120,250]); k=R.choice([3000,4000,5000,6500,8000]); f4=R.choice([0,.3,.6,1])
    S=[]
    for _ in range(q):
        s=b''
        for c in rnd(R,max(3,int(l*R.uniform(.5,1.5))),al): s+=bytes([c])*(4 if R.random()<f4 else 1)
        S.append(s)
    kr=R.choice([1,1,2]); tail=rnd(R,k//kr,al)*kr
    o=bytearray(); rt=rle_rows(tail); rs=[rle_rows(s) for s in S]; rows=0
    N=R.choice([824310,824310,830000,860000,899900])
    while True:
        i=R.randrange(q)
        if rows+rs[i]+rt>N-0: break
        o+=S[i]; rows+=rs[i]
    o+=bytes((j*7+3)%251 for j in range(max(0,N-rows-rt)))
    return bytes(o)+tail,(q,l,al,k,f4,kr,N)
b,XB=B(pairs=16500)
while time.time()-T0<float(sys.argv[2]):
    A,par=gen(R); r=one(A,9,18002); n+=1
    if not r or r[1]['sels']*50>36050: continue
    a=r[0]; b1=stream([b],3)
    e1=max(8100,(len(A)+40-4*(len(a)+len(b1)+14*2))//4//14+3)
    f=a+EMPTY()*e1+b1+EMPTY()*2; p=f'/dev/shm/rev-{seed}.bz2'; open(p,'wb').write(f)
    x,y=[int(subprocess.run(['../w/bin/peaks-'+m,'1','1',p],capture_output=True,text=True).stdout.split()[1]) for m in ('stock','final')]
    if best is None or y/x>best[0]:
        best=(y/x,x,y,par,len(A),r[1]['sels']); print(round(100*y/x-100,3),x,y,par,len(A),r[1]['sels'],flush=True); open(f'../best-w1-{seed}.bz2','wb').write(f)
print(n)
