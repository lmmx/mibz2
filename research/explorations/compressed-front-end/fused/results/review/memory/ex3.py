from fam import *
import subprocess,itertools
R=random.Random(3); L=[]; keep={}
def four(R,n,q,l,al,k,kal):
    """as pool, of runs of four: five rows for four bytes"""
    S=[b''.join(bytes([c])*4 for c in rnd(R,max(2,int(l*R.uniform(.5,1.5))),al)) for _ in range(q)]
    S=[x for x in S]
    o=bytearray(); rows=0
    while rows<n-k: s=R.choice(S); o+=s; rows+=len(s)//4*5
    return bytes(o)+rnd(R,k,kal)
for i in range(60):
    q=R.choice([2,3,4,6,8,12]); l=R.choice([30,60,100,200,300]); k=R.choice([5000,6500,8000,10000]); al=R.choice([60,200,250]); f4=R.random()<.4
    A=(four if f4 else pool)(R,825500,q,l,al,k,al)
    r=one(A,9,18002)
    if not r or r[1]['sels']*50>36000: continue
    f=f'../f/e3-{i}-{q}-{l}-{al}-{k}-{int(f4)}.bz2'; open(f,'wb').write(r[0]+EMPTY()*17000); L.append(f)
o=subprocess.run(['../w/bin/live-stock','1']+L,capture_output=True,text=True).stdout.split('\n')
res=sorted((int(x.split()[2]),x,y) for x,y in zip(o[::2],o[1::2]))
for r in res[:12]: print(r[1]); print(r[2])
print('..',res[-1][0])
import os
for r in res[12:]: os.remove('../f/'+r[1].split()[0])
