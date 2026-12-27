from fam import *
import subprocess
R=random.Random(1)
# (the same draws as ex1's second file)
pool(R,825500,4,700,200,4000,200); A=pool(R,825500,10,300,200,4000,200)
a,d=one(A,9,18002); print(d['sels']); L=[]
for k,al,sels in [(8300,200,1000),(8300,200,1900),(8300,200,240),(11900,200,None),(11900,50,240),(9000,250,300)]:
    B=rnd(R,k,al); b,e=one(B,3,sels)
    f=f'../f/e2-{k}-{al}-{sels}.bz2'; z=a+EMPTY()*15500+b+EMPTY()*1200; open(f,'wb').write(z); L.append(f)
    assert bz2.decompress(z)==A+B; print(f,e['sels'],len(e['syms']))
for n in 'stock','final': print(subprocess.run(['../w/bin/live-'+n,'1']+L,capture_output=True,text=True).stdout)
for n in 'stock','again','final': print(n,subprocess.run(['../w/bin/peaks-'+n,'1','2']+L,capture_output=True,text=True).stdout)
