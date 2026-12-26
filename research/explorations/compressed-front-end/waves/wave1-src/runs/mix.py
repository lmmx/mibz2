import sys,random
sys.path.insert(0,'/tmp/cfe/wave1/runs')
from ooo import *
MV=(1,[])
rnd=random.Random(7)
def tl(p): return 14 if rnd.random()<p else 5
def shipped_batch(p=0.0,miss=0.0):
    o=[]
    for i in range(4):
        o+=[MV,alu('ix','buf',p=P06),ld('e','ix',lat=tl(p)),MV,alu('c','e',p=P06),
            alu(None,'c',p=P06),alu('buf','buf','e',p=P06),MV,alu('x','e'),alu('live','live','x'),alu('e2','e',p=P06),st('o','bk','e2'),alu('bk','bk','c')]
        if i==3:
            o+=[alu(None,'in'),alu('t','in'),alu(None,'t'),ld('v','in'),(2,[(P06,1,('v',),'%a'),(P15,1,('%a',),'v')]),alu('v','v','live',p=P06),alu('buf','buf','v'),alu('t','live'),alu('t','t'),MV,alu('t2','t',p=P06),alu('in','in','t2'),alu('t','t'),alu('live','live','t'),MV]
    o+=[ld('l0'),alu('o','o','bk'),(1,[(LD,5,(),'%q'),(P0156,1,('%q','o'),'fl')]),alu(None,'fl',p=P06),MV,alu('r','o')]
    return o
def sched_batch(p=0.0,n=4,tag=''):
    o=[]
    for i in range(n):
        o+=[alu('ix','buf',f't{i%2}',p=P06),ld('e','ix',f't{i%2}',lat=tl(p)),alu('buf','buf','e',p=P06),alu('live','live','e'),
            alu('c','e',p=P06),alu(None,'c',p=P06),alu('e2','e',p=P06),st('o','e2')]
        # schedule read from the output position BEFORE this lookup: serves the next one
        o+=[ld(f't{(i+1)%2}','o'),alu(f't{(i+1)%2}',f't{(i+1)%2}')]
        o+=[alu('o','o','c')]
        if i%4==3:
            o+=[ld('v','in'),(2,[(P06,1,('v',),'%a'),(P15,1,('%a',),'v')]),alu('v','v','live',p=P06),alu('buf','buf','v'),alu('t','live',p=P15),alu('t','t',p=P06),alu('in','in','t'),alu('live','live')]
    o+=[alu(None,'o',p=P06)]
    return o
def literal(i,windowed,missp=0.0):
    a=rnd.randrange(24)  # byte: cursor dependency by name
    o=[ld('s','tz','q'),alu(None,'s',p=P06),alu('s','s',p=P06)]
    if not windowed: o+=[alu('tb')]
    o+=[(2,[(LD,5,('s',),'%1'),(P5,1,('%1','f0'),'g0')]),(2,[(LD,5,('s',),'%1'),(P5,1,('%1','f1'),'g1')]),
        (2,[(LD,5,('s',),'%1'),(P5,1,('%1','f1'),'g2')]),alu('n0','g0','g1',p=P015),(2,[(LD,5,('s',),'%1'),(P5,1,('%1','f0'),'g3')]),alu('f1','g2','g3',p=P015)]
    # f0 := n0
    o+=[(1,[(P0,2,('n0',),'a')]) ,alu('a','a')]
    o=[x for x in o]
    if not windowed: o+=[(1,[(P06,1,(),None)]),alu(None,'w',p=P06)]
    o+=[alu('t2','w',p=P1,l=3),alu('w','w',p=P15),alu('r','after','t2',p=P15),alu('r','r','tz',p=P06)]
    br=alu(None,'r',p=P06)
    if rnd.random()<missp: br=br+('miss',)
    o+=[br]
    o+=[ld('cur','a','m%d'%a),ld('end','a')]
    if not windowed: o+=[ld('spill')]
    o+=[alu('v','low',p=P5,l=2),alu('v','v',p=P5,l=3),alu('v','v',p=P01),alu('nn','cur','r'),alu(None,'nn','end',p=P06),st('cur','v'),(1,[(STA,1,('a',),None),(STD,5,('nn',),'m%d'%a)]),alu('low','low','r',p=P06)]
    if not windowed: o+=[MV]
    # rename n0->f0, t2->tz
    def ren(ins): return ins
    return o
def fix(lits):
    # program-order renames of f0/n0 and tz/t2 without extra slots
    out=[];cnt=0;f0='f0';tz='tz'
    for l in lits:
        nf='f0_%d'%(cnt%4); nt='tz_%d'%(cnt%4); cnt+=1
        for ins in l:
            us=[(p,lat,tuple(f0 if x=='f0' else nf if x=='n0' else tz if x=='tz' else nt if x=='t2' else x for x in s),(nf if d=='n0' else nt if d=='t2' else d)) for p,lat,s,d in ins[1]]
            out.append((ins[0],us)+tuple(ins[2:]))
        f0=nf; tz=nt
    return out,f0,tz
class Front:
    def __init__(s): s.f0='f0';s.tz='tz';s.c=0
    def window(s,k,windowed=True,missp=0.0,over=True):
        out=[]
        if windowed and over:
            out+=[MV,alu('b','q',p=P06),alu('sh','q'),ld('w','b'),alu('w','w','sh',p=P06),ld('after','b'),alu('after','after','sh',p=P06),alu('pp','q')]
        for i in range(k):
            l=literal(i,windowed,missp); nf='f0_%d'%(s.c%4); nt='tz_%d'%(s.c%4); s.c+=1
            for ins in l:
                us=[(p,lat,tuple(s.f0 if x=='f0' else nf if x=='n0' else s.tz if x=='tz' else nt if x=='t2' else x for x in ss),(nf if d=='n0' else nt if d=='t2' else d)) for p,lat,ss,d in ins[1]]
                out.append((ins[0],us)+tuple(ins[2:]))
            s.f0=nf;s.tz=nt
        if windowed and over: out+=[alu(None,'w',p=P06),alu('q','q',s.tz),alu(None,'q',p=P06)]
        return out
def slots(p): return sum(i[0] for i in p)
def run(name,prog,per,unit): 
    c=sim(prog); print(f"{name:58} slots/{unit} {slots(prog)/per:6.2f}  cycles/{unit} {c/per:6.2f}  slots a cycle {slots(prog)/c:.2f}"); return c/per
N=60
if __name__=='__main__':
    for p in (0,0.1):
        run(f'shipped batches, table L1 miss {p}',sum((shipped_batch(p) for _ in range(N)),[]),4*N,'lookup')
        run(f'scheduled batches, table L1 miss {p}',sum((sched_batch(p) for _ in range(N)),[]),4*N,'lookup')
    for mp in (0,0.055,0.1):
        f=Front(); run(f'front as shipped, miss a literal {mp}',sum((f.window(1,False,mp) for _ in range(600)),[]),600,'literal')
        f=Front(); run(f'front, windows of 8, miss {mp}',sum((f.window(8,True,mp) for _ in range(75)),[]),600,'literal')
        f=Front(); run(f'front, windows of 12, miss {mp}',sum((f.window(12,True,mp) for _ in range(50)),[]),600,'literal')
