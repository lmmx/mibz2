import sys
sys.path.insert(0,'/tmp/cfe/wave1/runs')
import mix
from fuse import *
MASK=[ld('mx','q'),ld('my','q'),alu('m1','mx',p=P01),alu('m2','mx',p=P015),alu('m2','m2',p=P01),alu('m3','my',p=P01),alu('m4','my',p=P015),alu('m4','m4',p=P01),alu('w','m2',p=P0,l=4),alu('w2','m4',p=P0,l=4),alu('after','m1',p=P0,l=4),alu('a2','m3',p=P0,l=4),alu('w2','w2',p=P06),alu('w','w','w2'),alu('a2','a2',p=P06),alu('after','after','a2'),alu('w','w'),alu('after','after')]
def fused2(iters,k,seq,miss,pm,oh):
    f=Front(); out=[]; nl=0
    for i in range(iters):
        n=seq[i%len(seq)]
        out+=fill(HU[:oh])+sched_batch(pm,n)+spill(HU[:oh])+[alu('bk','o'),alu(None,'bk',p=P06),alu(None,'bk',p=P06)]
        w=f.window(k,True,miss,over=False)
        out+=fill(FR[:2])[:min(oh,2)]+MASK+w+[alu(None,'w',p=P06),alu('q','q',f.tz),alu(None,'q',p=P06)]+spill(FR[:2])[:min(oh,2)]
        nl+=k
    return out,nl
for rs in (97,64):
  for miss in (0.055,0.08):
    def avg(fn):
        r=[]
        for sd in (3,4,5,6):
            mix.rnd.seed(sd); p,n=fn(); r.append(sim(p,rs_max=rs)/n)
        return sum(r)/len(r)
    a=avg(lambda:(lambda f:(sum((f.window(8,True,miss) for _ in range(60)),[]),480))(Front()))*64.49
    s=avg(lambda:(lambda f:(sum((f.window(1,False,miss+.026) for _ in range(480)),[]),480))(Front()))*64.49
    b=avg(lambda:(sum((sched_batch(0.02) for _ in range(80)),[]),320))*52.0
    print(f"RS {rs} miss {miss}: shipped front {s:.0f}, windowed {a:.0f}, scheduled Huffman {b:.0f}: windowed+Huffman {a+b:.0f}")
    for k,seq in ((10,(8,)),(8,(8,4,8,4,8)),(5,(4,))):
        for oh in (0,3,6):
            c=avg(lambda:fused2(480//k,k,seq,miss,0.15,oh))*64.49
            print(f"   interleaved K {k} oh {oh}: {c:.0f}  saves {a+b-c:.0f}")
