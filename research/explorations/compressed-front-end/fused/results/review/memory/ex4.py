from fam import *
import subprocess,sys,os
R=random.Random(3)
def join(a,b,out,e2=600):
    """empty streams so many that the estimate of the output is just enough"""
    e1=(out-4*(len(a)+len(b)+14*e2))//4//14+3
    return a+EMPTY()*max(e1,8100)+b+EMPTY()*e2
if __name__=='__main__':
    src=[f for f in sorted(os.listdir('../f')) if f.startswith('e3-')]
    L=[]
    B1={}
    for name,B in [('pairs',rnd(R,5500,200)*2),('pairs250',rnd(R,5800,250)*2),('mix',rnd(R,7000,250)+bytes([1])*300+rnd(R,500,200)*2),('trip',rnd(R,3800,250)*3)]:
        b,e=one(B,3,1000); print(name,e['sels'],len(e['syms'])); B1[name]=(b,B)
    for f in src[:12]:
        z=open('../f/'+f,'rb').read(); k=z.find(EMPTY()); a=z[:k]
        for name,(b,B) in B1.items():
            y=join(a,b,825500+len(B)); g=f'../f/e4-{f[3:-4]}-{name}.bz2'; open(g,'wb').write(y); L.append(g)
    for f in L: bz2.decompress(open(f,'rb').read())
    o={n:subprocess.run(['../w/bin/peaks-'+n,'1','1']+L,capture_output=True,text=True).stdout.split('\n')[:-1] for n in ('stock','again','final')}
    res=sorted(((int(y.split()[1])/int(x.split()[1])*100-100,x.split()[1],y.split()[1],x.split()[0]) for x,y in zip(o['stock'],o['final'])),reverse=True)
    assert o['stock']==o['again']
    for r in res[:10]: print(r)
    print(res[-1])
    for n in 'stock','final': print(subprocess.run(['../w/bin/live-'+n,'1','../f/'+res[0][3]],capture_output=True,text=True).stdout)
