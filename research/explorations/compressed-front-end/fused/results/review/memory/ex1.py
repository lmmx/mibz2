from fam import *
import subprocess
R=random.Random(1); L=[]
for q,l,al,k,kal in [(4,700,200,4000,200),(10,300,200,4000,200),(30,100,200,4000,200),(100,30,200,2000,200),(10,300,60,8000,200),(10,300,200,8000,20),(60,50,200,8000,200),(3,1000,200,10000,200)]:
    A=pool(R,825500,q,l,al,k,kal); r=one(A,9,18002)
    if not r: print('no'); continue
    f=f'../f/e1-{q}-{l}-{al}-{k}-{kal}.bz2'; open(f,'wb').write(r[0]+EMPTY()*15500); L.append(f)
    print(f,'sels',r[1]['sels'],len(r[0]))
print(subprocess.run(['../w/bin/live-stock','1']+L,capture_output=True,text=True).stdout)
